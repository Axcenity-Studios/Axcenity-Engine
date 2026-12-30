//! Facial animation F3 and F4: face profiles, FaceRig and FaceControls,
//! then expressions, layers, blinks and gaze.

use std::path::Path;
use std::sync::Arc;

use axcenity_assets::{
    Assets, Bone, BoneTransform, FaceProfile, FaceProfiles, Model, ModelMaterial, MorphTarget,
    Primitive, Rig, ShapeWeight,
};
use axcenity_core::face::{FACE_CONTROLS, face_control};
use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::{Mat4, Quat, Vec3};

use crate::retarget::Severity;
use crate::{
    Animators, CompiledVisemes, FaceProblem, FaceRig, built_in_face_profile, check_face,
    choose_face_profile,
};
use axcenity_assets::VisemeMap;

fn bone(name: &str, parent: Option<usize>, at: Vec3, rotation: Quat) -> Bone {
    Bone {
        name: name.into(),
        parent,
        rest: BoneTransform {
            translation: at,
            rotation,
            scale: Vec3::ONE,
        },
    }
}

/// A head (turned `head_turn` at rest) with a jaw and two eyes, and blend
/// shapes named as ARKit names them, plus one no profile knows.
fn head(head_turn: Quat) -> Model {
    let triangle = Primitive::new(
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        vec![[0.0, 0.0, 1.0]; 3],
        Vec::new(),
        vec![0, 1, 2],
        ModelMaterial::default(),
    );
    let mut model = Model::from_primitives(vec![triangle]).unwrap();
    model.morph_targets = [("eyeBlinkLeft", 0.1), ("jawOpen", 0.0), ("Freckles", 0.3)]
        .into_iter()
        .map(|(name, default_weight)| MorphTarget {
            name: name.into(),
            default_weight,
        })
        .collect();
    model.rig = Some(Arc::new(Rig {
        bones: vec![
            bone("Head", None, Vec3::new(0.0, 1.6, 0.0), head_turn),
            bone("Jaw", Some(0), Vec3::new(0.0, -0.05, 0.02), Quat::IDENTITY),
            bone(
                "eye.L",
                Some(0),
                Vec3::new(0.03, 0.05, 0.08),
                Quat::IDENTITY,
            ),
            bone(
                "eye.R",
                Some(0),
                Vec3::new(-0.03, 0.05, 0.08),
                Quat::IDENTITY,
            ),
        ],
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    }));
    model
}

fn controls(set: &[(&str, f32)]) -> Vec<f32> {
    let mut values = vec![0.0; FACE_CONTROLS.len()];
    for (name, value) in set {
        values[face_control(name).unwrap()] = *value;
    }
    values
}

/// Where `bone`'s +Z points in the file's space once `pose` is applied.
fn pointing(model: &Model, pose: &[BoneTransform], bone: usize) -> Vec3 {
    let rig = model.rig.as_ref().unwrap();
    rig.world(pose)[bone].transform_vector3(Vec3::Z).normalize()
}

#[test]
fn the_profile_naming_the_most_shapes_is_chosen_unless_one_is_named() {
    let model = head(Quat::IDENTITY);
    let none = FaceProfiles::default();
    let (name, _) = choose_face_profile(&model, &none, "").unwrap();
    assert_eq!(name, "arkit", "two ARKit shapes beat none");
    let mut own = FaceProfile::new();
    own.controls = vec![
        (
            "Blink_Left".into(),
            vec![ShapeWeight::new("eyeBlinkLeft", 1.0)],
        ),
        ("Cheek_Puff".into(), vec![ShapeWeight::new("Freckles", 1.0)]),
        ("Jaw_Open".into(), vec![ShapeWeight::new("jawOpen", 1.0)]),
    ];
    let project = FaceProfiles {
        profiles: vec![("assets/faces/mine.face.json".into(), own)],
        problems: Vec::new(),
    };
    let (name, _) = choose_face_profile(&model, &project, "").unwrap();
    assert_eq!(name, "assets/faces/mine.face.json", "three beat two");
    let (name, _) = choose_face_profile(&model, &project, "ARKit").unwrap();
    assert_eq!(name, "arkit", "a built-in by name, any case");
    let missing = choose_face_profile(&model, &project, "nope").unwrap_err();
    assert!(missing.contains("nope"), "{missing}");
    // A model with no shapes anyone names gets the standard profile.
    let mut bare = head(Quat::IDENTITY);
    bare.morph_targets.clear();
    assert_eq!(choose_face_profile(&bare, &none, "").unwrap().0, "axcenity");
}

/// A head with eye bones and the lids' shapes under the standard names,
/// with or without look shapes.
fn lidded_head(look_shapes: bool, eye_bones: bool) -> (Model, FaceProfile) {
    let mut model = head(Quat::IDENTITY);
    let mut shapes = vec![
        "Blink_Left",
        "Blink_Right",
        "Eye_Wide_Left",
        "Eye_Wide_Right",
    ];
    if look_shapes {
        shapes.extend(["Eye_Look_Down", "Eye_Look_Up"]);
    }
    model.morph_targets = shapes
        .into_iter()
        .map(|name| MorphTarget {
            name: name.into(),
            default_weight: 0.0,
        })
        .collect();
    if !eye_bones {
        let mut rig = (**model.rig.as_ref().unwrap()).clone();
        rig.bones.truncate(2);
        model.rig = Some(Arc::new(rig));
    }
    (model, built_in_face_profile("axcenity").unwrap())
}

/// Eyes turned by bones take their lids with them (Paul, 2026-12-08: a
/// character looking down at its hands with its lids wide open "looks
/// somewhat creepy primarily because there is no eyelid movement"). A
/// bone turns only the eyeball, so the face rig lowers the upper lids by
/// the blink shapes as the eyes look down and lifts them by the wide
/// shapes as they look up.
#[test]
fn the_lids_go_with_eyes_that_turn_by_bones() {
    let (model, profile) = lidded_head(false, true);
    let (face, _) = FaceRig::bind(&model, "axcenity", &profile);
    let weights = |face: &FaceRig, model: &Model, set: &[(&str, f32)]| {
        let mut weights = Vec::new();
        face.weights(model, &controls(set), &mut weights);
        weights
    };
    // [Blink_Left, Blink_Right, Eye_Wide_Left, Eye_Wide_Right]
    assert_eq!(weights(&face, &model, &[]), [0.0; 4], "looking ahead");
    // All the way down is 20 degrees: a third of the way to closed.
    let down = weights(&face, &model, &[("Eye_Look_Down", 1.0)]);
    assert!((down[0] - 20.0 / 60.0).abs() < 1e-6, "{down:?}");
    assert_eq!(down[0], down[1], "both lids");
    assert_eq!(down[2..], [0.0, 0.0]);
    let half = weights(&face, &model, &[("Eye_Look_Down", 0.5)]);
    assert!((half[0] - 10.0 / 60.0).abs() < 1e-6, "it goes with the eye");
    // Up is 25 degrees, and the lids lift half as far as they drop.
    let up = weights(&face, &model, &[("Eye_Look_Up", 1.0)]);
    assert!((up[2] - 0.5 * 25.0 / 60.0).abs() < 1e-6, "{up:?}");
    assert_eq!(up[..2], [0.0, 0.0]);
    assert_eq!(up[2], up[3]);
    // Sideways moves no lid.
    assert_eq!(weights(&face, &model, &[("Eye_Look_Left", 1.0)]), [0.0; 4]);
    // A blink still closes the eye, and no further; a half blink closes
    // what the look left open by half.
    let blink = weights(
        &face,
        &model,
        &[
            ("Eye_Look_Down", 1.0),
            ("Blink_Left", 1.0),
            ("Blink_Right", 0.5),
        ],
    );
    assert_eq!(blink[0], 1.0);
    assert!((blink[1] - (0.5 + 0.5 / 3.0)).abs() < 1e-6, "{blink:?}");

    // The lid stops where a blink would: an eye already closed by
    // Eye_Closed has nothing left for it, and a squint leaves 29%.
    let closed = weights(
        &face,
        &model,
        &[
            ("Eye_Look_Down", 1.0),
            ("Eye_Closed_Left", 1.0),
            ("Eye_Squint_Right", 1.0),
        ],
    );
    assert_eq!(closed[0], 0.0, "{closed:?}");
    assert!((closed[1] - 0.29).abs() < 1e-6, "{closed:?}");

    // A profile can turn it off, or down; a value that is no share is held
    // to one.
    for (follow, expected) in [
        (0.0, 0.0),
        (0.5, 1.0 / 6.0),
        (7.0, 1.0 / 3.0),
        (f32::NAN, 0.0),
    ] {
        let mut own = profile.clone();
        own.limits.lids_follow = follow;
        let (face, _) = FaceRig::bind(&model, "own", &own);
        let down = weights(&face, &model, &[("Eye_Look_Down", 1.0)]);
        assert!((down[0] - expected).abs() < 1e-6, "{follow}: {down:?}");
    }
    let read = FaceProfile::from_json(r#"{ "format_version": 1, "limits": { "lids_follow": 0 } }"#);
    assert_eq!(read.unwrap().limits.lids_follow, 0.0);
    assert_eq!(profile.limits.lids_follow, 1.0, "on unless a profile says");

    // Eyes that look by shapes are left to their shapes, which move the
    // lids as their author made them.
    let (model, profile) = lidded_head(true, false);
    let (face, _) = FaceRig::bind(&model, "axcenity", &profile);
    let down = weights(&face, &model, &[("Eye_Look_Down", 1.0)]);
    assert_eq!(down, [0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    assert_eq!(face.lids(&controls(&[("Eye_Look_Down", 1.0)])), (0.0, 0.0));
}

#[test]
fn controls_set_the_shapes_they_drive_and_leave_the_others_as_the_file_has_them() {
    let model = head(Quat::IDENTITY);
    let (name, profile) = choose_face_profile(&model, &FaceProfiles::default(), "").unwrap();
    let (face, problems) = FaceRig::bind(&model, &name, &profile);
    assert!(
        problems.iter().all(|p| p.severity() != Severity::Error),
        "a built-in profile's shapes the model lacks aren't errors: {problems:?}"
    );
    let mut weights = Vec::new();
    face.weights(&model, &controls(&[]), &mut weights);
    assert_eq!(weights, [0.0, 0.0, 0.3], "driven shapes rest at 0");
    face.weights(
        &model,
        &controls(&[
            ("Blink_Left", 1.0),
            ("Jaw_Open", 0.5),
            ("Eye_Look_Left", 1.0),
        ]),
        &mut weights,
    );
    assert_eq!(weights, [1.0, 0.5, 0.3]);
    // Values are held to 0 to 1.
    face.weights(&model, &controls(&[("Blink_Left", 7.0)]), &mut weights);
    assert_eq!(weights[0], 1.0);
    // Blink_Left, Eye_Closed_Left and Jaw_Open move shapes; the look
    // controls and Jaw_Left/Right turn bones.
    assert_eq!(face.controls_used(), 3 + 4 + 2);
}

#[test]
fn eyes_and_jaw_turn_about_the_bodys_axes_within_their_limits() {
    for head_turn in [
        Quat::IDENTITY,
        Quat::from_rotation_y(1.2) * Quat::from_rotation_x(0.3),
    ] {
        let model = head(head_turn);
        let rig = model.rig.clone().unwrap();
        let (face, _) = FaceRig::bind(
            &model,
            "axcenity",
            &crate::built_in_face_profile("axcenity").unwrap(),
        );
        let rest = rig.rest_pose();
        // The body's left (eye.R to eye.L), up and forward at rest.
        let world = rig.world(&rest);
        let left = (world[2].w_axis - world[3].w_axis).truncate().normalize();
        let forward = left.cross(Vec3::Y).normalize();
        let up = forward.cross(left);

        let mut pose = rest.clone();
        face.turn(&mut pose, &controls(&[("Eye_Look_Left", 1.0)]));
        for eye in [2, 3] {
            let expected =
                Quat::from_axis_angle(up, 30f32.to_radians()) * pointing(&model, &rest, eye);
            let turned = pointing(&model, &pose, eye);
            assert!(turned.dot(expected) > 0.9999, "{turned} {expected}");
            let before = pointing(&model, &rest, eye);
            assert!(
                turned.dot(left) > before.dot(left) + 0.4,
                "looks to the character's left"
            );
        }
        assert_eq!(pose[1], rest[1], "the jaw stays");

        let mut pose = rest.clone();
        face.turn(
            &mut pose,
            &controls(&[("Jaw_Open", 1.0), ("Eye_Look_Up", 1.0)]),
        );
        let chin = pointing(&model, &pose, 1);
        let before = pointing(&model, &rest, 1);
        assert!((chin.angle_between(before).to_degrees() - 25.0).abs() < 0.01);
        assert!(chin.dot(up) < before.dot(up), "the jaw drops");
        assert!(
            pointing(&model, &pose, 2).dot(up) > before.dot(up),
            "the eyes look up"
        );
    }
}

#[test]
fn a_profile_that_doesnt_fit_says_what_is_wrong() {
    let model = head(Quat::IDENTITY);
    let text = r#"{
        "format_version": 1,
        "controls": {
            "Blink_Left": "eyeBlinkLeft",
            "Blink": "eyeBlinkLeft",
            "Blink_Left": "jawOpen",
            "Jaw_Open": [ { "shape": "jawOpen" }, { "shape": "jawOpen", "weight": 0.5 } ],
            "Cheek_Puff": "puff",
            "Mouth_Wide": [ { "shape": "Freckles", "weight": 3 } ]
        },
        "bones": { "Jaw": "", "LeftEye": "eyeball_left", "Nose": "nose" },
        "limits": { "look_up": 120 }
    }"#;
    let profile = FaceProfile::from_json(text).unwrap();
    let problems = check_face(&model, "assets/faces/bad.face.json", &profile);
    let has = |wanted: &FaceProblem| problems.contains(wanted);
    assert!(has(&FaceProblem::UnknownControl("Blink".into())));
    assert!(has(&FaceProblem::RepeatedControl("Blink_Left".into())));
    assert!(has(&FaceProblem::RepeatedShape {
        control: "Jaw_Open".into(),
        shape: "jawOpen".into()
    }));
    assert!(has(&FaceProblem::MissingShape {
        control: "Cheek_Puff".into(),
        shape: "puff".into()
    }));
    assert!(has(&FaceProblem::BadWeight {
        control: "Mouth_Wide".into(),
        shape: "Freckles".into(),
        weight: 3.0
    }));
    assert!(has(&FaceProblem::MissingBone {
        role: "LeftEye".into(),
        bone: "eyeball_left".into()
    }));
    assert!(has(&FaceProblem::UnknownBoneRole("Nose".into())));
    assert!(has(&FaceProblem::BadLimit {
        name: "look_up",
        degrees: 120.0
    }));
    // eye.R is still found by name, and Jaw_Open has a shape.
    assert!(!has(&FaceProblem::NoEyes) && !has(&FaceProblem::NoJaw));
    for problem in &problems {
        assert!(!problem.to_string().is_empty());
    }

    // No eye or jaw bones and no shapes for them.
    let mut flat = head(Quat::IDENTITY);
    flat.rig = None;
    flat.morph_targets.truncate(1);
    let problems = check_face(
        &flat,
        "arkit",
        &crate::built_in_face_profile("arkit").unwrap(),
    );
    assert!(problems.contains(&FaceProblem::NoEyes));
    assert!(problems.contains(&FaceProblem::NoJaw));
    let Some(FaceProblem::MissingControls(missing)) = problems
        .iter()
        .find(|problem| matches!(problem, FaceProblem::MissingControls(_)))
    else {
        panic!("{problems:?}");
    };
    assert_eq!(
        missing.len(),
        FACE_CONTROLS.len() - 2,
        "only the two blinks"
    );
}

const FRAME: f64 = 1.0 / 60.0;

fn face_controls(world: &mut World, part: InstanceId, set: &[(&str, f64)]) -> InstanceId {
    let face = world.create(ClassName::FaceControls).unwrap();
    for (name, value) in set {
        world
            .set_property(face, name, Value::Number(*value))
            .unwrap();
    }
    world.set_parent(face, Some(part)).unwrap();
    face
}

fn mesh_part(world: &mut World, mesh: &str) -> InstanceId {
    let part = world.create(ClassName::MeshPart).unwrap();
    world
        .set_property(part, "MeshId", Value::String(mesh.into()))
        .unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    part
}

/// How `eye` is turned from rest in `posed`, in the file's space (the
/// fitted space is squashed).
fn eye_turn(rig: &Rig, eye: usize, posed: &axcenity_assets::Posed) -> Quat {
    let joint = rig
        .joints
        .iter()
        .position(|joint| joint.bone == eye)
        .unwrap();
    let before = rig.joint_matrices(&rig.rest_pose())[joint];
    let after = posed.joints()[joint];
    (rig.fit.inverse() * after * before.inverse() * rig.fit)
        .to_scale_rotation_translation()
        .1
}

fn humanoid() -> (Assets, &'static str) {
    let assets =
        Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"));
    let mesh = "assets/models/Humanoid/Humanoid.glb";
    assets.model_blocking(mesh).unwrap();
    (assets, mesh)
}

/// Found in play (2026-12-30): a player's character, lively and reacting
/// to its body as a spawned one is, moved its mouth as if talking, without
/// a sound or a line: riding a metro train read as a sprint, and it
/// panted. A face nobody asked to speak keeps its lips together, standing
/// or carried along (by what its movement record says), with its own
/// small movements, blinks and glances going on.
#[test]
fn a_face_nobody_told_to_speak_keeps_its_lips_still() {
    let (assets, mesh) = humanoid();
    let mut world = World::new();
    let part = mesh_part(&mut world, mesh);
    let face = face_controls(&mut world, part, &[("Liveliness", 0.7), ("Reactions", 1.0)]);
    let animator = world.create(ClassName::Animator).unwrap();
    world.set_parent(animator, Some(part)).unwrap();
    let mut animators = Animators::new();
    let opening = ["Jaw_Open", "Mouth_Open", "Mouth_Funnel", "Mouth_Pucker"]
        .map(|name| face_control(name).unwrap());
    let mut most = [0.0_f32; 4];
    let mut position = Vec3::new(0.0, 3.0, 0.0);
    for frame in 0..(40.0 / FRAME) as usize {
        // Twenty seconds standing, then twenty riding a train at 40
        // units a second, standing in it.
        if frame as f64 * FRAME >= 20.0 {
            position.x += (40.0 * FRAME) as f32;
        }
        world
            .set_property(
                part,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(
                    position.x, position.y, position.z,
                )),
            )
            .unwrap();
        world.animator_mut(animator).unwrap().movement =
            Some(axcenity_core::locomotion::MoveFrame {
                grounded: true,
                ..Default::default()
            });
        animators.update(&mut world, &assets, FRAME);
        let shown = animators.shown_face(part).expect("a face");
        for (most, &control) in most.iter_mut().zip(&opening) {
            *most = most.max(shown[control]);
        }
    }
    assert_eq!(animators.take_errors(), Vec::<String>::new());
    assert!(
        most.iter().all(|&most| most < 0.02),
        "Jaw, Open, Funnel, Pucker at most {most:?}"
    );
    assert!(world.face(face).unwrap().lip_sync.is_none());
}

#[test]
fn face_controls_turn_a_skinned_characters_eyes() {
    // The character example's default humanoid has LeftEye and
    // RightEye, and faces +Z.
    let assets =
        Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"));
    let mesh = "assets/models/Humanoid/Humanoid.glb";
    let model = assets.model_blocking(mesh).unwrap();
    let rig = model.rig.clone().unwrap();
    let eye = rig.bone("LeftEye").unwrap();
    let mut world = World::new();
    let part = mesh_part(&mut world, mesh);
    let face = face_controls(&mut world, part, &[("Eye_Look_Left", 1.0)]);
    let mut animators = Animators::new();
    animators.update(&mut world, &assets, FRAME);
    let errors = animators.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
    let posed = animators
        .poses()
        .get(&part)
        .expect("a face poses its MeshPart");
    let looks = |posed: &axcenity_assets::Posed| eye_turn(&rig, eye, posed);
    let turn = looks(posed);
    let ahead = turn * Vec3::Z;
    assert!(
        (turn.angle_between(Quat::IDENTITY).to_degrees() - 30.0).abs() < 1.0,
        "{turn:?}"
    );
    assert!(ahead.x > 0.4, "toward the character's left (+X): {ahead}");

    // Off, it rests (nothing else poses the part, so it isn't posed).
    world
        .set_property(face, "Enabled", Value::Bool(false))
        .unwrap();
    animators.update(&mut world, &assets, FRAME);
    assert!(animators.poses().get(&part).is_none());
}

/// A character's eyes and teeth are parts of their own, which follow the
/// body's bones by name (Character Studio's base models): the look and
/// the jaw a face turns reach them, or the eyes would stare ahead and the
/// lower teeth stay shut inside an open mouth.
#[test]
fn the_eye_and_jaw_turns_of_a_face_reach_the_bodys_parts() {
    let assets = Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters"));
    let mesh = |object: &str| format!("human/HumanParts.glb#AxcenityHuman/{object}");
    let mut world = World::new();
    let body = mesh_part(&mut world, &mesh("Body"));
    let mut parts = Vec::new();
    for (object, bone, degrees) in [("Eyes", "LeftEye", 30.0_f32), ("Teeth", "Jaw", 25.0)] {
        let part = world.create(ClassName::MeshPart).unwrap();
        world
            .set_property(part, "MeshId", Value::String(mesh(object)))
            .unwrap();
        world.set_parent(part, Some(body)).unwrap();
        parts.push((part, object, bone, degrees));
    }
    let face = face_controls(
        &mut world,
        body,
        &[("Eye_Look_Left", 1.0), ("Jaw_Open", 1.0)],
    );
    world
        .set_property(face, "ProceduralEnabled", Value::Bool(false))
        .unwrap();
    let mut animators = Animators::new();
    animators.update(&mut world, &assets, FRAME);
    let errors = animators.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
    for (part, object, bone, degrees) in parts {
        let model = assets.model_blocking(&mesh(object)).unwrap();
        let rig = model.rig.clone().unwrap();
        let posed = animators
            .poses()
            .get(&part)
            .unwrap_or_else(|| panic!("{object} follows the body"));
        let turn = eye_turn(&rig, rig.bone(bone).unwrap(), posed);
        let turned = turn.angle_between(Quat::IDENTITY).to_degrees();
        assert!(
            (turned - degrees).abs() < 1.0,
            "{object}'s {bone} turned {turned} degrees, not {degrees}"
        );
    }
}

#[test]
fn face_controls_set_a_still_models_blend_shapes() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-face-controls-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // A square with two shapes and no skeleton.
    #[rustfmt::skip]
    let floats: Vec<f32> = vec![
        -1.0, -1.0, 0.0,  1.0, -1.0, 0.0,  1.0, 1.0, 0.0,  -1.0, 1.0, 0.0,
        0.0, 0.0, 0.0,  0.0, 0.0, 0.0,  0.0, 0.0, 1.0,  0.0, 0.0, 0.0,
        0.0, 0.0, 0.0,  1.0, 0.0, 0.0,  0.0, 0.0, 0.0,  0.0, 0.0, 0.0,
    ];
    let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
    let mut bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    bytes.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    std::fs::write(folder.join("face.bin"), &bytes).unwrap();
    std::fs::write(
        folder.join("face.gltf"),
        r#"{
        "asset": { "version": "2.0" },
        "buffers": [ { "uri": "face.bin", "byteLength": 156 } ],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 48, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 96, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 144, "byteLength": 12 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
              "min": [-1, -1, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3",
              "min": [0, 0, 0], "max": [0, 0, 1] },
            { "bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 0, 0] },
            { "bufferView": 3, "componentType": 5123, "count": 6, "type": "SCALAR" }
        ],
        "meshes": [ { "name": "Face",
            "primitives": [ { "attributes": { "POSITION": 0 }, "indices": 3,
                "targets": [ { "POSITION": 1 }, { "POSITION": 2 } ] } ],
            "weights": [0, 0.25],
            "extras": { "targetNames": ["Blink_Left", "Mouth_Smile_Left"] } } ],
        "nodes": [ { "name": "Face", "mesh": 0 } ],
        "scenes": [ { "nodes": [0] } ],
        "scene": 0
    }"#,
    )
    .unwrap();
    let assets = Assets::new(&folder);
    assets.model_blocking("face.gltf").unwrap();
    let mut world = World::new();
    let part = mesh_part(&mut world, "face.gltf");
    let face = face_controls(&mut world, part, &[("Blink_Left", 0.75)]);
    let mut animators = Animators::new();
    animators.update(&mut world, &assets, FRAME);
    assert_eq!(animators.take_errors(), Vec::<String>::new());
    let posed = animators.poses().get(&part).expect("posed for its face");
    assert_eq!(
        posed.morph_weights(),
        [0.75, 0.0],
        "the standard profile fits"
    );

    // A profile of the project's own, by path.
    std::fs::create_dir_all(folder.join("assets/faces")).unwrap();
    std::fs::write(
        folder.join("assets/faces/smiley.face.json"),
        r#"{ "format_version": 1, "controls": { "Blink_Left": "Mouth_Smile_Left" } }"#,
    )
    .unwrap();
    // As the editor's file watcher does.
    assets.forget("assets/faces/smiley.face.json");
    world
        .set_property(
            face,
            "Profile",
            Value::String("assets/faces/smiley.face.json".into()),
        )
        .unwrap();
    animators.update(&mut world, &assets, FRAME);
    let posed = animators.poses().get(&part).unwrap();
    assert_eq!(
        posed.morph_weights(),
        [0.0, 0.75],
        "the file's shapes rest as it has them"
    );

    // A profile that isn't there is said once.
    world
        .set_property(face, "Profile", Value::String("nope".into()))
        .unwrap();
    animators.update(&mut world, &assets, FRAME);
    animators.update(&mut world, &assets, FRAME);
    let errors = animators.take_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("nope"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn gaze_turns_the_eyes_toward_a_position_and_ahead_when_it_goes_behind() {
    let (assets, mesh) = humanoid();
    let model = assets.model_blocking(mesh).unwrap();
    let rig = model.rig.clone().unwrap();
    let eye = rig.bone("LeftEye").unwrap();
    let mut world = World::new();
    let part = mesh_part(&mut world, mesh);
    let face = face_controls(&mut world, part, &[("IdleMotion", 0.0)]);
    world
        .set_property(face, "BlinkEnabled", Value::Bool(false))
        .unwrap();
    world
        .set_property(face, "GazeMode", Value::String("Position".into()))
        .unwrap();
    world
        .set_property(face, "GazeSmoothing", Value::Number(0.0))
        .unwrap();
    // Far off to its left (+X) and ahead (+Z), at about eye height.
    let look_at = |world: &mut World, x: f32, z: f32| {
        world
            .set_property(
                face,
                "GazePosition",
                Value::Vector3(axcenity_core::Vector3::new(x, 0.0, z)),
            )
            .unwrap();
    };
    look_at(&mut world, 100.0, 100.0);
    let mut animators = Animators::new();
    for _ in 0..30 {
        animators.update(&mut world, &assets, FRAME);
    }
    assert_eq!(animators.take_errors(), Vec::<String>::new());
    let turn = eye_turn(&rig, eye, animators.poses().get(&part).unwrap());
    let ahead = turn * Vec3::Z;
    assert!(
        (turn.angle_between(Quat::IDENTITY).to_degrees() - 30.0).abs() < 2.0,
        "45° off, held to the 30° limit: {turn:?}"
    );
    assert!(ahead.x > 0.4, "{ahead}");

    // Behind, the eyes give up and look ahead.
    look_at(&mut world, 0.0, -100.0);
    animators.update(&mut world, &assets, FRAME);
    let turn = eye_turn(&rig, eye, animators.poses().get(&part).unwrap());
    assert!(
        turn.angle_between(Quat::IDENTITY).to_degrees() < 1.0,
        "{turn:?}"
    );
}

#[test]
fn a_laughing_face_keeps_looking_at_what_it_looks_at() {
    // Laughing narrows the eyes (squint, lower lids, cheeks) but turns
    // none of their looks, so in play the gaze still follows its target.
    let (assets, mesh) = humanoid();
    let model = assets.model_blocking(mesh).unwrap();
    let rig = model.rig.clone().unwrap();
    let eye = rig.bone("LeftEye").unwrap();
    let mut world = World::new();
    let part = mesh_part(&mut world, mesh);
    let face = face_controls(&mut world, part, &[("IdleMotion", 0.0)]);
    for (name, value) in [
        ("BlinkEnabled", Value::Bool(false)),
        ("GazeMode", Value::String("Position".into())),
        ("GazeSmoothing", Value::Number(0.0)),
        // To its left (+X) and ahead (+Z), at about eye height, within the
        // 30° limit.
        (
            "GazePosition",
            Value::Vector3(axcenity_core::Vector3::new(10.0, 0.0, 100.0)),
        ),
    ] {
        world.set_property(face, name, value).unwrap();
    }
    let looks = |world: &mut World| {
        let mut animators = Animators::new();
        for _ in 0..30 {
            animators.update(world, &assets, FRAME);
        }
        assert_eq!(animators.take_errors(), Vec::<String>::new());
        eye_turn(&rig, eye, animators.poses().get(&part).unwrap())
    };
    let plain = looks(&mut world);
    world
        .face_mut(face)
        .unwrap()
        .expressions
        .push(axcenity_core::face::ExpressionPlay {
            name: "Laughing".into(),
            intensity: 1.0,
            target_intensity: 1.0,
            presence: 1.0,
            target_presence: 1.0,
            transition: Some(0.0),
            weight: 1.0,
            priority: 0,
            asymmetry: 0.0,
            order: 0,
        });
    let laughing = looks(&mut world);
    assert!(
        (5.0..28.0).contains(&plain.angle_between(Quat::IDENTITY).to_degrees()),
        "turned toward it, short of the limit: {plain:?}"
    );
    assert!(
        laughing.angle_between(plain).to_degrees() < 1.0,
        "the laugh turns the eyes as the plain face does: {laughing:?} {plain:?}"
    );
}

#[test]
fn expressions_overrides_and_blinks_reach_the_shapes() {
    let (assets, mesh) = humanoid();
    let mut world = World::new();
    let part = mesh_part(&mut world, mesh);
    let face = face_controls(&mut world, part, &[("Mouth_Smile_Left", 0.25)]);
    // The profile turns no bones for a smile, so this checks what the
    // layers make through a FaceRig directly.
    let model = assets.model_blocking(mesh).unwrap();
    let profile = crate::built_in_face_profile("axcenity").unwrap();
    let (rig, _) = FaceRig::bind(&model, "axcenity", &profile);
    let compose_with = |world: &mut World, motion: &mut crate::face_play::FaceMotion, dt: f64| {
        let mut heads = std::collections::HashMap::new();
        let layers = crate::face_world::face_layers(
            world,
            &assets,
            face,
            part,
            &model,
            motion,
            crate::face_world::Lookers {
                viewer: None,
                heads: &mut heads,
                around: None,
            },
            crate::face_play::FaceDetail::at(crate::FaceLod::Full, true),
            dt,
            &mut Vec::new(),
        )
        .unwrap();
        layers.compose(&rig, None, None)
    };
    let compose = |world: &mut World, dt: f64| {
        compose_with(world, &mut crate::face_play::FaceMotion::new(3), dt)
    };
    let at = |controls: &[f32], name: &str| controls[face_control(name).unwrap()];
    assert_eq!(at(&compose(&mut world, 0.0), "Mouth_Smile_Left"), 0.25);

    let state = world.face_mut(face).unwrap();
    state.expressions.push(axcenity_core::face::ExpressionPlay {
        name: "happy".into(),
        intensity: 1.0,
        target_intensity: 1.0,
        presence: 1.0,
        target_presence: 1.0,
        transition: None,
        weight: 1.0,
        priority: 0,
        asymmetry: 0.0,
        order: 0,
    });
    let controls = compose(&mut world, 0.0);
    let happy_smile = crate::face_play::built_in_expression("Happy")
        .unwrap()
        .controls["Mouth_Smile_Left"];
    assert_eq!(
        at(&controls, "Mouth_Smile_Left"),
        happy_smile,
        "Happy over the base"
    );

    // An override goes over everything; a masked layer leaves its controls.
    let state = world.face_mut(face).unwrap();
    state
        .overrides
        .insert(face_control("Mouth_Smile_Left").unwrap(), 0.1);
    assert_eq!(at(&compose(&mut world, 0.0), "Mouth_Smile_Left"), 0.1);
    let state = world.face_mut(face).unwrap();
    state.overrides.clear();
    state.layers.insert(
        axcenity_core::face::FaceLayer::Expression,
        axcenity_core::face::FaceLayerSetting {
            mask: axcenity_core::face::face_mask_controls("Eyes"),
            ..Default::default()
        },
    );
    assert_eq!(at(&compose(&mut world, 0.0), "Mouth_Smile_Left"), 0.25);

    // The eyes blink by themselves within the longest wait between
    // blinks, and the expression stays on. Happy's squint (through the
    // mask) has the lids part of the way shut already, and the blink
    // closes the rest.
    let squint = crate::face_play::built_in_expression("Happy")
        .unwrap()
        .controls
        .get("Eye_Squint_Left")
        .copied()
        .unwrap_or(0.0);
    let mut motion = crate::face_play::FaceMotion::new(3);
    let mut closed = 0.0f32;
    let mut room = 0.0f32;
    for _ in 0..(7.0 / FRAME) as usize {
        let controls = compose_with(&mut world, &mut motion, FRAME);
        assert!((at(&controls, "Eye_Squint_Left") - squint).abs() < 1e-4);
        closed = closed.max(at(&controls, "Blink_Left").min(at(&controls, "Blink_Right")));
        room = crate::face_play::blink_room(&controls)[0];
    }
    // (A frame can fall just either side of the blink's fullest moment.)
    assert!(
        closed <= room + 1e-3 && closed > room - 0.02,
        "{closed} against {room}"
    );
    assert_eq!(world.face(face).unwrap().expressions.len(), 1);
}

#[test]
fn a_lip_sync_keeps_time_with_its_sound_and_fades_out_when_it_stops() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-lip-sync-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("voice")).unwrap();
    std::fs::write(
        folder.join("voice/hi.lipsync.json"),
        r#"{ "format_version": 1, "duration": 2,
            "visemes": [ { "time": 0, "viseme": "AI" }, { "time": 1, "viseme": "MBP" } ] }"#,
    )
    .unwrap();
    let assets = Assets::new(&folder);
    let model = head(Quat::IDENTITY);
    let mut world = World::new();
    let part = mesh_part(&mut world, "none.glb");
    let face = face_controls(&mut world, part, &[("Mouth_Open", 0.1)]);
    let sound = world.create(ClassName::Sound).unwrap();
    world.set_parent(sound, Some(part)).unwrap();
    world.face_mut(face).unwrap().lip_sync = Some(axcenity_core::face::LipSyncPlay {
        path: "voice/hi.lipsync.json".into(),
        time: 0.0,
        speed: 1.0,
        sound: Some(sound),
        heard: false,
        weight: 1.0,
        target_weight: 1.0,
        fade: 0.1,
    });
    let profile = crate::built_in_face_profile("axcenity").unwrap();
    let (rig, _) = FaceRig::bind(&model, "axcenity", &profile);
    let mut motion = crate::face_play::FaceMotion::new(1);
    let mut step = |world: &mut World, dt: f64| {
        let mut heads = std::collections::HashMap::new();
        let mut problems = Vec::new();
        let layers = crate::face_world::face_layers(
            world,
            &assets,
            face,
            part,
            &model,
            &mut motion,
            crate::face_world::Lookers {
                viewer: None,
                heads: &mut heads,
                around: None,
            },
            crate::face_play::FaceDetail::at(crate::FaceLod::Full, true),
            dt,
            &mut problems,
        )
        .unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        let controls = layers.compose(&rig, None, None);
        let at = |name| controls[face_control(name).unwrap()];
        (at("Mouth_Open"), at("Jaw_Open"))
    };
    let time = |world: &World| world.face(face).unwrap().lip_sync.as_ref().map(|p| p.time);
    // The Sound hasn't started: the line waits on AI's first frame.
    let (open, jaw) = step(&mut world, 0.5);
    assert_eq!(time(&world), Some(0.0));
    assert!(
        (open - 0.3).abs() < 1e-5 && (jaw - 0.45).abs() < 1e-5,
        "{open} {jaw}"
    );
    world
        .set_property(sound, "Playing", Value::Bool(true))
        .unwrap();
    world
        .set_property(sound, "PlaybackSpeed", Value::Number(2.0))
        .unwrap();
    step(&mut world, 0.6);
    assert_eq!(time(&world), Some(1.2), "twice as fast as the Sound");
    let (open, _) = step(&mut world, 0.0);
    assert!(open < 0.01, "MBP: closed, over the base's 0.1: {open}");
    // The Sound stops: the line fades out over 0.1 s and the face is its
    // own again.
    world
        .set_property(sound, "Playing", Value::Bool(false))
        .unwrap();
    step(&mut world, 0.05);
    let (open, _) = step(&mut world, 0.05);
    assert!((open - 0.1).abs() < 1e-5, "{open}");
    assert!(world.face(face).unwrap().lip_sync.is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_preview_poses_the_face_and_frames_the_head() {
    let model = head(Quat::IDENTITY);
    let profile = built_in_face_profile("arkit").unwrap();
    let (rig, _) = FaceRig::bind(&model, "arkit", &profile);
    let posed = crate::pose_face(&model, &rig, &controls(&[("Jaw_Open", 0.5)]));
    // jawOpen at half; eyeBlinkLeft driven (so 0); Freckles keeps its own.
    assert_eq!(posed.morph_weights(), &[0.0, 0.5, 0.3]);
    let at = crate::face_point(&model, &rig).unwrap();
    assert!((at - Vec3::new(0.0, 1.6, 0.0)).length() < 1e-5, "{at}");
    let moving = face_control("Jaw_Open").unwrap();
    assert!(rig.moves(moving));
    assert!(!rig.moves(face_control("Cheek_Puff").unwrap()));
    assert!(!rig.moves(FACE_CONTROLS.len()));
    let mut lip = VisemeMap::default();
    lip.visemes
        .insert("AI".into(), [("Jaw_Open".into(), 0.8)].into());
    let (compiled, problems) = CompiledVisemes::new(&lip);
    assert!(problems.is_empty());
    let mut values = controls(&[("Jaw_Open", 0.2), ("Brow_Lower_Left", 0.4)]);
    let mut weights = [0.0; 12];
    weights[1] = 1.0;
    compiled.apply(&weights, &mut values);
    assert!(
        (values[moving] - 0.8).abs() < 1e-6,
        "the mouth covers the jaw"
    );
    assert_eq!(values[face_control("Brow_Lower_Left").unwrap()], 0.4);
}

#[test]
fn far_and_unseen_faces_cost_less_and_say_so() {
    let (assets, mesh) = humanoid();
    let mut world = World::new();
    let part = mesh_part(&mut world, mesh);
    let face = face_controls(&mut world, part, &[("Eye_Look_Left", 1.0)]);
    world
        .set_property(face, "LodDistance", Value::Number(10.0))
        .unwrap();
    let mut animators = Animators::new();
    let look = Some(axcenity_core::Vector3::new(0.0, 0.0, 1.0));
    let from = |z: f32| Some(axcenity_core::Vector3::new(0.0, 0.0, -z));

    // Near and in view: whole, every frame.
    animators.set_viewer(from(5.0), look);
    for _ in 0..3 {
        animators.update(&mut world, &assets, FRAME);
    }
    let stats = animators.face_stats();
    assert_eq!(stats.faces, [1, 0, 0, 0]);
    assert_eq!(stats.evaluated, 1);
    assert!(stats.controls >= 4, "the eyes turn: {stats:?}");
    assert!(animators.poses().get(&part).is_some());

    // Past LodDistance: worked out 15 times a second, the rest reused.
    animators.set_viewer(from(12.0), look);
    let mut evaluated = 0;
    for _ in 0..60 {
        animators.update(&mut world, &assets, FRAME);
        evaluated += animators.face_stats().evaluated;
        assert_eq!(animators.face_stats().faces, [0, 1, 0, 0]);
        assert!(animators.poses().get(&part).is_some(), "still shown");
    }
    assert!((14..=17).contains(&evaluated), "{evaluated}");

    // Out of view: the face rests, so nothing poses the character.
    animators.set_viewer(from(5.0), Some(axcenity_core::Vector3::new(0.0, 0.0, -1.0)));
    animators.update(&mut world, &assets, FRAME);
    assert_eq!(animators.face_stats().faces, [0, 0, 0, 1]);
    assert_eq!(animators.face_stats().controls, 0);
    assert!(animators.poses().get(&part).is_none());

    // LodDistance 0 keeps it whole however far.
    world
        .set_property(face, "LodDistance", Value::Number(0.0))
        .unwrap();
    animators.set_viewer(from(500.0), look);
    animators.update(&mut world, &assets, FRAME);
    assert_eq!(animators.face_stats().faces, [1, 0, 0, 0]);
    assert!(animators.take_errors().is_empty());
}

#[test]
fn a_face_without_procedural_motion_doesnt_blink_or_look_about() {
    let (assets, mesh) = humanoid();
    let mut world = World::new();
    let part = mesh_part(&mut world, mesh);
    let face = face_controls(&mut world, part, &[]);
    world
        .set_property(face, "ProceduralEnabled", Value::Bool(false))
        .unwrap();
    world
        .set_property(face, "GazeMode", Value::String("Camera".into()))
        .unwrap();
    world
        .set_property(face, "BlinkIntervalMax", Value::Number(0.2))
        .unwrap();
    world
        .set_property(face, "BlinkIntervalMin", Value::Number(0.1))
        .unwrap();
    let model = assets.model_blocking(mesh).unwrap();
    let rig = model.rig.clone().unwrap();
    let eye = rig.bone("LeftEye").unwrap();
    let mut animators = Animators::new();
    animators.set_viewer(
        Some(axcenity_core::Vector3::new(3.0, 1.0, 3.0)),
        Some(axcenity_core::Vector3::new(-1.0, 0.0, -1.0)),
    );
    for _ in 0..90 {
        animators.update(&mut world, &assets, FRAME);
        let posed = animators.poses().get(&part).expect("posed");
        let turn = eye_turn(&rig, eye, posed);
        assert!(
            turn.angle_between(Quat::IDENTITY) < 1e-3,
            "the eyes stay ahead"
        );
    }
}

/// At part strength a smile's corners lead and its lips part later: Happy
/// at a quarter lifts the corners a quarter of the way, its upper lip
/// (which bares the teeth) about a twelfth. Full strength is the preset.
#[test]
fn a_weak_smile_lifts_its_corners_before_its_lips_part() {
    use axcenity_core::face::{ExpressionPlay, FaceState};
    let layer_at = |strength: f64| {
        let mut state = FaceState::default();
        state.expressions.push(ExpressionPlay {
            name: "Happy".into(),
            intensity: strength,
            target_intensity: strength,
            presence: 1.0,
            target_presence: 1.0,
            transition: None,
            weight: 1.0,
            priority: 0,
            asymmetry: 0.0,
            order: 0,
        });
        crate::face_play::advance_expressions(
            &mut state,
            &axcenity_assets::FaceExpressions::default(),
            0.0,
            &mut Vec::new(),
        )
    };
    let happy = crate::face_play::built_in_expression("Happy").unwrap();
    let preset = |name: &str| happy.controls[name];
    let at = |layer: &crate::face_play::LayerValues, name: &str| {
        layer.value[face_control(name).unwrap()]
    };
    let quarter = layer_at(0.25);
    let corner = at(&quarter, "Mouth_Smile_Left") / preset("Mouth_Smile_Left");
    assert!(
        (corner - 0.25f32.powf(crate::face_play::LEADING_SOONER)).abs() < 1e-6,
        "{corner}"
    );
    assert!(corner > 0.35, "a quarter smile already reads: {corner}");
    let lip = at(&quarter, "Upper_Lip_Raise") / preset("Upper_Lip_Raise");
    assert!(
        (lip - 0.25f32.powf(crate::face_play::PARTING_LATER)).abs() < 1e-6,
        "{lip}"
    );
    assert!(lip < 0.1, "{lip}");
    let full = layer_at(1.0);
    assert_eq!(at(&full, "Upper_Lip_Raise"), preset("Upper_Lip_Raise"));
    assert_eq!(crate::face_play::strength_for("Jaw_Open", 1.5), 1.5);
    assert_eq!(crate::face_play::strength_for("Brow_Raise_Left", 0.5), 0.5);
}

#[test]
fn a_lines_stressed_word_marks_the_brows_and_head_by_its_mood() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-speech-accent-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("voice")).unwrap();
    // One phrase, its stressed word at 0.6 s, said angrily.
    std::fs::write(
        folder.join("voice/told.lipsync.json"),
        r#"{ "format_version": 1, "duration": 1.5, "mood": "Angry",
            "visemes": [ { "time": 0, "viseme": "AI" }, { "time": 1, "viseme": "MBP" } ],
            "cues": [ { "time": 0.1, "kind": "phrase_start" },
                      { "time": 0.6, "kind": "emphasis" },
                      { "time": 1.2, "kind": "phrase_end" } ] }"#,
    )
    .unwrap();
    let assets = Assets::new(&folder);
    let model = head(Quat::IDENTITY);
    let run = |expressiveness: f64| {
        let mut world = World::new();
        let part = mesh_part(&mut world, "none.glb");
        let face = face_controls(&mut world, part, &[]);
        world
            .set_property(face, "SpeechExpressiveness", Value::Number(expressiveness))
            .unwrap();
        world.face_mut(face).unwrap().lip_sync = Some(axcenity_core::face::LipSyncPlay {
            path: "voice/told.lipsync.json".into(),
            time: 0.0,
            speed: 1.0,
            sound: None,
            heard: false,
            weight: 1.0,
            target_weight: 1.0,
            fade: 0.1,
        });
        let mut motion = crate::face_play::FaceMotion::new(1);
        let mut accents = Vec::new();
        for _ in 0..(1.6 / FRAME) as usize {
            let mut heads = std::collections::HashMap::new();
            let mut problems = Vec::new();
            let layers = crate::face_world::face_layers(
                &mut world,
                &assets,
                face,
                part,
                &model,
                &mut motion,
                crate::face_world::Lookers {
                    viewer: None,
                    heads: &mut heads,
                    around: None,
                },
                crate::face_play::FaceDetail::at(crate::FaceLod::Full, true),
                FRAME,
                &mut problems,
            )
            .unwrap();
            assert!(problems.is_empty(), "{problems:?}");
            accents.push(layers.procedural.accent);
        }
        accents
    };
    let accents = run(1.0);
    let at = |seconds: f64| accents[(seconds / FRAME).round() as usize - 1];
    // Angry stress lowers the brows and nods on the word.
    let word = at(0.6);
    assert!(word.brow_raise < -0.1, "{word:?}");
    assert!(word.head_pitch > 1.0, "{word:?}");
    // Before the phrase, nothing; Expressiveness 0 turns it off.
    assert_eq!(at(0.05), crate::face_life::Accent::default());
    assert!(
        run(0.0)
            .iter()
            .all(|accent| accent.brow_raise == 0.0 && accent.head_pitch == 0.0)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// The character's own lid placement adds to the eye controls by how open
/// each eye still is, so blinks and closed eyes shut as before.
mod lid_placement {
    use axcenity_core::face::{FACE_CONTROLS, face_control};

    use crate::face_play::LidPlacement;

    fn at(out: &[f32], name: &str) -> f32 {
        out[face_control(name).unwrap()]
    }

    fn controls(set: &[(&str, f32)]) -> Vec<f32> {
        let mut out = vec![0.0; FACE_CONTROLS.len()];
        for &(name, value) in set {
            out[face_control(name).unwrap()] = value;
        }
        out
    }

    #[test]
    fn none_changes_nothing() {
        let mut out = controls(&[("Blink_Left", 0.4), ("Eye_Wide_Right", 0.2)]);
        let before = out.clone();
        LidPlacement::default().apply(&mut out);
        assert_eq!(out, before);
    }

    #[test]
    fn a_raised_upper_lid_opens_the_eye_and_still_blinks_shut() {
        let lids = LidPlacement {
            upper: 1.0,
            lower: 0.0,
        };
        let mut open = controls(&[]);
        lids.apply(&mut open);
        assert!((at(&open, "Eye_Wide_Left") - 0.5).abs() < 1e-6);
        assert!((at(&open, "Eye_Wide_Right") - 0.5).abs() < 1e-6);
        // Mid-blink the placement is half there; shut, it's gone.
        let mut half = controls(&[("Blink_Left", 0.5)]);
        lids.apply(&mut half);
        assert!((at(&half, "Eye_Wide_Left") - 0.25).abs() < 1e-6);
        let mut shut = controls(&[("Blink_Left", 1.0), ("Eye_Closed_Right", 1.0)]);
        lids.apply(&mut shut);
        assert_eq!(at(&shut, "Eye_Wide_Left"), 0.0);
        assert_eq!(at(&shut, "Eye_Wide_Right"), 0.0);
    }

    #[test]
    fn a_heavy_upper_lid_never_closes_past_shut() {
        let lids = LidPlacement {
            upper: -1.0,
            lower: 0.0,
        };
        let mut open = controls(&[]);
        lids.apply(&mut open);
        assert!((at(&open, "Eye_Closed_Left") - 0.3).abs() < 1e-6);
        // A full blink adds nothing more: the lid still stops at the other.
        let mut shut = controls(&[("Blink_Left", 1.0)]);
        lids.apply(&mut shut);
        assert_eq!(at(&shut, "Eye_Closed_Left"), 0.0);
        assert!((at(&shut, "Eye_Closed_Right") - 0.3).abs() < 1e-6);
    }

    #[test]
    fn a_raised_lower_lid_lifts_an_open_eye_only() {
        let lids = LidPlacement {
            upper: 0.0,
            lower: 1.0,
        };
        let mut out = controls(&[("Eye_Closed_Left", 1.0)]);
        lids.apply(&mut out);
        assert_eq!(at(&out, "Lower_Lid_Raise_Left"), 0.0);
        assert!((at(&out, "Lower_Lid_Raise_Right") - 0.5).abs() < 1e-6);
        assert_eq!(at(&out, "Eye_Squint_Right"), 0.0);
    }

    #[test]
    fn attributes_are_kept_to_their_ranges() {
        let lids = LidPlacement::from_attributes(|name| match name {
            "UpperLidHeight" => Some(3.0),
            "LowerLidHeight" => Some(-2.0),
            _ => None,
        });
        assert_eq!(
            lids,
            LidPlacement {
                upper: 1.0,
                lower: 0.0
            }
        );
        let lids =
            LidPlacement::from_attributes(|name| (name == "UpperLidHeight").then_some(f64::NAN));
        assert_eq!(lids, LidPlacement::default());
    }
}

/// The skin round the eyes doesn't fold through itself in the smiling,
/// screaming and grieving faces, on either default body: the raised cheek
/// had turned faces under the lower lids past edge-on, which the engine drew
/// as dark jagged slivers (2026-12-28; `awake.py`'s `cheek_unfolded`).
/// Pain's squeezed eye still folds a few faces in its inner corners, where
/// the closing lid itself folds, so it isn't listed.
#[test]
fn the_skin_round_the_eyes_doesnt_fold_in_the_smiles() {
    use axcenity_assets::{ModelFormat, Pick, load_models};

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(root.join("assets/characters/human/HumanParts.glb")).unwrap();
    let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
    let model = &load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap()[0];
    let size = Vec3::from(model.size);
    let center = Vec3::from(model.center);
    let body = &model.primitives[0];
    // Back in the file's metres (the model is fitted into a unit cube).
    let rest: Vec<Vec3> = body
        .positions
        .iter()
        .map(|p| Vec3::from(*p) * size + center)
        .collect();
    let shape = |name: &str| -> Vec<Vec3> {
        let target = model
            .morph_targets
            .iter()
            .position(|t| t.name == name)
            .unwrap_or_else(|| panic!("the body has {name}"));
        let mut moves = vec![Vec3::ZERO; rest.len()];
        for morph in body.morphs.iter().filter(|m| m.target as usize == target) {
            for (&corner, delta) in morph.corners.iter().zip(&morph.positions) {
                moves[corner as usize] = Vec3::from(*delta) * size;
            }
        }
        moves
    };
    let facing = |points: &[Vec3], t: &[u32]| {
        let [a, b, c] = [0, 1, 2].map(|k| points[t[k] as usize]);
        (b - a).cross(c - a).normalize_or_zero()
    };
    // The faces round the eyes: beside the nose to the temples, from the
    // cheek's top to the brows, in front of the eyeballs.
    let round_eyes: Vec<&[u32]> = body
        .indices
        .chunks(3)
        .filter(|t| {
            let middle = (rest[t[0] as usize] + rest[t[1] as usize] + rest[t[2] as usize]) / 3.0;
            (0.012..0.055).contains(&middle.x.abs())
                && (1.615..1.665).contains(&middle.y)
                && middle.z > 0.1
        })
        .collect();
    assert!(
        round_eyes.len() > 500,
        "{} faces round the eyes",
        round_eyes.len()
    );
    let feminine = shape("Frame_Feminine");
    let mut shapes = std::collections::HashMap::new();
    for face in ["Laughing", "Excited", "Happy", "Screaming", "Grief"] {
        let text = std::fs::read_to_string(root.join(format!(
            "crates/anim/faces/expressions/{face}.expression.json"
        )))
        .unwrap();
        let preset: serde_json::Value = serde_json::from_str(&text).unwrap();
        let controls = preset["controls"].as_object().unwrap();
        for (frame, body_name) in [(0.0, "masculine"), (1.0, "feminine")] {
            let mut posed: Vec<Vec3> = rest
                .iter()
                .zip(&feminine)
                .map(|(p, f)| *p + frame * *f)
                .collect();
            for (name, value) in controls {
                // The tongue's and the teeth's controls move other meshes.
                if !model.morph_targets.iter().any(|t| &t.name == name) {
                    continue;
                }
                let moves = shapes.entry(name.clone()).or_insert_with(|| shape(name));
                let value = value.as_f64().unwrap() as f32;
                for (p, m) in posed.iter_mut().zip(moves.iter()) {
                    *p += value * *m;
                }
            }
            let folded: Vec<Vec3> = round_eyes
                .iter()
                .filter(|t| facing(&rest, t).dot(facing(&posed, t)) < 0.0)
                .map(|t| {
                    (rest[t[0] as usize] + rest[t[1] as usize] + rest[t[2] as usize])
                        * (1000.0 / 3.0)
                })
                .collect();
            assert!(
                folded.is_empty(),
                "{face} on the {body_name} body folds {} faces round the eyes, at (mm) {:?}",
                folded.len(),
                folded
            );
        }
    }
}

#[test]
fn a_line_whose_mood_changes_moves_the_face_from_one_to_the_next() {
    use axcenity_core::face::face_control;
    let folder = std::env::temp_dir().join(format!(
        "axcenity-speech-moods-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("voice")).unwrap();
    // "Thank you. But I can't stay.": Happy, then Sad from 0.9 s.
    std::fs::write(
        folder.join("voice/stay.lipsync.json"),
        r#"{ "format_version": 1, "duration": 2.0, "mood": "Sad", "mood_weight": 1.0,
            "visemes": [ { "time": 0, "viseme": "AI" }, { "time": 1.8, "viseme": "Silence" } ],
            "moods": [ { "time": 0.0, "mood": "Happy" }, { "time": 0.9, "mood": "Sad" } ] }"#,
    )
    .unwrap();
    let assets = Assets::new(&folder);
    let model = head(Quat::IDENTITY);
    let mut world = World::new();
    let part = mesh_part(&mut world, "none.glb");
    let face = face_controls(&mut world, part, &[]);
    world.face_mut(face).unwrap().lip_sync = Some(axcenity_core::face::LipSyncPlay {
        path: "voice/stay.lipsync.json".into(),
        time: 0.0,
        speed: 1.0,
        sound: None,
        heard: false,
        weight: 1.0,
        target_weight: 1.0,
        fade: 0.1,
    });
    let cheek = face_control("Cheek_Raise_Left").unwrap();
    let inner = face_control("Brow_Inward_Left").unwrap();
    let mut motion = crate::face_play::FaceMotion::new(1);
    let mut frames = Vec::new();
    for _ in 0..(1.6 / FRAME) as usize {
        let mut heads = std::collections::HashMap::new();
        let mut problems = Vec::new();
        let layers = crate::face_world::face_layers(
            &mut world,
            &assets,
            face,
            part,
            &model,
            &mut motion,
            crate::face_world::Lookers {
                viewer: None,
                heads: &mut heads,
                around: None,
            },
            crate::face_play::FaceDetail::at(crate::FaceLod::Full, true),
            FRAME,
            &mut problems,
        )
        .unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        frames.push((layers.dialogue.value[cheek], layers.dialogue.value[inner]));
    }
    let at = |seconds: f64| frames[(seconds / FRAME).round() as usize - 1];
    let (cheek_happy, inner_happy) = at(0.6);
    assert!(
        cheek_happy > 0.5,
        "smiling cheeks while thankful: {cheek_happy}"
    );
    assert!(inner_happy < 0.4, "{inner_happy}");
    let (cheek_sad, inner_sad) = at(1.5);
    assert!(cheek_sad < 0.05, "the smile has gone: {cheek_sad}");
    assert!(
        inner_sad > 0.7,
        "the brows go up in the middle: {inner_sad}"
    );
    // Halfway through the change, some of each: no jump.
    let (cheek_mid, inner_mid) = at(0.9);
    assert!(cheek_mid > 0.1 && cheek_mid < cheek_happy, "{cheek_mid}");
    assert!(
        inner_mid > inner_happy && inner_mid < inner_sad,
        "{inner_mid}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// No closed mouth on either default body shows a lip from behind or a
/// tooth through a lip, seen straight on and from three-quarters each
/// side: the masculine Grief once pushed its lower lip up through the
/// upper one, which drew pale bumps along the upper lip (2026-12-30).
/// An orthographic depth buffer over the mouth, a ray every half
/// millimetre: the nearest surface on a ray mustn't be one of the Body's
/// faces turned away (its skin seen through its skin), nor a tooth with
/// the lip's surface less than 2.5 mm behind it (a tooth inside the lip,
/// poking out). The feminine body's teeth are fitted to it when it's
/// drawn, so only its skin is checked here.
#[test]
fn no_closed_mouth_shows_skin_or_teeth_through_its_lips() {
    use axcenity_assets::{ModelFormat, Pick, load_models};

    struct Piece {
        rest: Vec<Vec3>,
        indices: Vec<u32>,
        shapes: std::collections::HashMap<String, Vec<Vec3>>,
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(root.join("assets/characters/human/HumanParts.glb")).unwrap();
    let piece = |name: &str| -> Piece {
        let picks = [Pick::Objects(vec![format!("AxcenityHuman/{name}")])];
        let model = &load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap()[0];
        let (size, center) = (Vec3::from(model.size), Vec3::from(model.center));
        let part = &model.primitives[0];
        let rest: Vec<Vec3> = part
            .positions
            .iter()
            .map(|p| Vec3::from(*p) * size + center)
            .collect();
        let mut shapes = std::collections::HashMap::new();
        for (target, morph_target) in model.morph_targets.iter().enumerate() {
            let mut moves = vec![Vec3::ZERO; rest.len()];
            for morph in part.morphs.iter().filter(|m| m.target as usize == target) {
                for (&corner, delta) in morph.corners.iter().zip(&morph.positions) {
                    moves[corner as usize] = Vec3::from(*delta) * size;
                }
            }
            shapes.insert(morph_target.name.clone(), moves);
        }
        Piece {
            rest,
            indices: part.indices.clone(),
            shapes,
        }
    };
    let (body, teeth) = (piece("Body"), piece("Teeth"));
    let posed = |piece: &Piece, controls: &[(String, f32)]| -> Vec<Vec3> {
        let mut points = piece.rest.clone();
        for (name, value) in controls {
            if let Some(moves) = piece.shapes.get(name) {
                for (p, m) in points.iter_mut().zip(moves) {
                    *p += *value * *m;
                }
            }
        }
        points
    };
    let mut faces: Vec<(String, Vec<(String, f32)>)> = vec![("Rest".to_owned(), Vec::new())];
    let mut files: Vec<_> = std::fs::read_dir(root.join("crates/anim/faces/expressions"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    for file in files {
        let preset: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let controls: Vec<(String, f32)> = preset["controls"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| (name.clone(), value.as_f64().unwrap() as f32))
            .collect();
        let value = |name: &str| {
            controls
                .iter()
                .find(|(n, _)| n == name)
                .map_or(0.0, |(_, v)| *v)
        };
        // Closed: the jaw shut and the lips not parted.
        if value("Jaw_Open") > 0.05 || value("Mouth_Open") > 0.1 {
            continue;
        }
        let name = file.file_name().unwrap().to_str().unwrap();
        faces.push((name.split('.').next().unwrap().to_owned(), controls));
    }
    assert!(faces.len() > 25, "{} closed mouths", faces.len());
    let looks = [0f32, 40.0, -40.0].map(|degrees| {
        let r = degrees.to_radians();
        Vec3::new(-r.sin(), 0.0, -r.cos())
    });
    let mut problems = Vec::new();
    for (frame, body_name) in [(0.0, "masculine"), (1.0, "feminine")] {
        for (face, controls) in &faces {
            let mut controls = controls.clone();
            controls.push(("Frame_Feminine".to_owned(), frame));
            let skin = posed(&body, &controls);
            // The lips' front, where the mouth is this face.
            let front = body
                .rest
                .iter()
                .zip(&skin)
                .filter(|(r, _)| r.x.abs() < 0.004 && (1.55..1.58).contains(&r.y))
                .map(|(_, p)| *p)
                .max_by(|a, b| a.z.total_cmp(&b.z))
                .unwrap();
            let near =
                |p: Vec3| p.x.abs() < 0.07 && (p.y - front.y).abs() < 0.06 && p.z > front.z - 0.06;
            let teeth_posed = (frame == 0.0).then(|| posed(&teeth, &controls));
            for (look, along) in ["front", "left", "right"].into_iter().zip(looks) {
                let across = Vec3::Y.cross(along).normalize();
                let up = along.cross(across);
                // A depth buffer: half a millimetre a cell, 56 by 24 mm.
                const CELL: f32 = 0.0005;
                let (columns, rows) = (113usize, 49usize);
                let corner = front - across * (56.0 * CELL) - up * (24.0 * CELL);
                let mut nearest = vec![(f32::INFINITY, 0u8); columns * rows];
                let mut skin_depth = vec![f32::INFINITY; columns * rows];
                let mut draw = |points: &[Vec3], indices: &[u32], tooth: bool| {
                    for t in indices.chunks(3) {
                        let [a, b, c] = [0, 1, 2].map(|k| points[t[k] as usize]);
                        if !near((a + b + c) / 3.0) {
                            continue;
                        }
                        let away = (b - a).cross(c - a).dot(along) > 0.0;
                        let flat = |p: Vec3| {
                            ((p - corner).dot(across) / CELL, (p - corner).dot(up) / CELL)
                        };
                        let [(ax, ay), (bx, by), (cx, cy)] = [a, b, c].map(flat);
                        let area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
                        if area.abs() < 1e-9 {
                            continue;
                        }
                        let x0 = ax.min(bx).min(cx).ceil().max(0.0) as usize;
                        let x1 = (ax.max(bx).max(cx).floor() as isize).min(columns as isize - 1);
                        let y0 = ay.min(by).min(cy).ceil().max(0.0) as usize;
                        let y1 = (ay.max(by).max(cy).floor() as isize).min(rows as isize - 1);
                        if x1 < 0 || y1 < 0 {
                            continue;
                        }
                        for y in y0..=y1 as usize {
                            for x in x0..=x1 as usize {
                                let (px, py) = (x as f32, y as f32);
                                let wa = ((bx - px) * (cy - py) - (cx - px) * (by - py)) / area;
                                let wb = ((cx - px) * (ay - py) - (ax - px) * (cy - py)) / area;
                                let wc = 1.0 - wa - wb;
                                if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                                    continue;
                                }
                                let depth = (wa * a + wb * b + wc * c).dot(along);
                                let cell = y * columns + x;
                                if !tooth {
                                    skin_depth[cell] = skin_depth[cell].min(depth);
                                }
                                if depth < nearest[cell].0 {
                                    nearest[cell] = (depth, u8::from(away) + 2 * u8::from(tooth));
                                }
                            }
                        }
                    }
                };
                draw(&skin, &body.indices, false);
                if let Some(teeth_posed) = &teeth_posed {
                    draw(teeth_posed, &teeth.indices, true);
                }
                let through = nearest
                    .iter()
                    .filter(|(depth, what)| depth.is_finite() && *what == 1)
                    .count();
                let poking = nearest
                    .iter()
                    .zip(&skin_depth)
                    .filter(|((depth, what), skin)| *what >= 2 && **skin - *depth < 0.0025)
                    .count();
                if through + poking > 0 {
                    problems.push(format!(
                        "{face} ({body_name}, {look}): skin seen through skin on {through} rays, teeth through a lip on {poking}"
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
