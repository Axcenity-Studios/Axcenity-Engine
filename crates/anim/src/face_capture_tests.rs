//! Face capture C3b: a performance (a clip keying a face's controls, such
//! as a face take's) holds the parts it moves, and the face's own blinks,
//! glances, brow and head motion and lip sync step aside for them.

use std::path::Path;

use axcenity_assets::{Assets, BoneTransform};
use axcenity_core::face::{CaptureMask, face_control};
use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::Quat;

use crate::bones::bone_numbers;
use crate::face_play::{CAPTURE_RELEASE, FaceDetail, FaceLayers, FaceLod, FaceMotion};
use crate::face_world::{Lookers, face_layers};
use crate::files::{Interp, PropertyKeyframe, PropertyName, PropertyTrack};
use crate::{Animators, ClipFile, FaceRig};

const FRAME: f64 = 1.0 / 60.0;
const MESH: &str = "assets/models/Humanoid/Humanoid.glb";

fn sample() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character")
}

/// The sample Humanoid in a MeshPart with a lively, quick-blinking
/// FaceControls named as a face take's clip keys it.
fn lively_humanoid(world: &mut World) -> (InstanceId, InstanceId) {
    let part = world.create(ClassName::MeshPart).unwrap();
    world
        .set_property(part, "MeshId", Value::String(MESH.into()))
        .unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    let face = world.create(ClassName::FaceControls).unwrap();
    world.set_name(face, "FaceControls").unwrap();
    for (name, value) in [
        ("Liveliness", 1.0),
        ("BlinkIntervalMin", 0.1),
        ("BlinkIntervalMax", 0.2),
    ] {
        world
            .set_property(face, name, Value::Number(value))
            .unwrap();
    }
    world.set_parent(face, Some(part)).unwrap();
    (part, face)
}

#[test]
fn a_held_face_doesnt_blink_or_lip_sync_and_gives_both_back_when_let_go() {
    let assets = Assets::new(sample());
    let model = assets.model_blocking(MESH).unwrap();
    let profile = crate::built_in_face_profile("axcenity").unwrap();
    let (rig, _) = FaceRig::bind(&model, "axcenity", &profile);
    let mut world = World::new();
    let (part, face) = lively_humanoid(&mut world);
    // A long line, said angrily so it marks the brows and head too.
    let line = crate::speech::say_path(
        "No, I told you that I would never go back there again, not after what happened.",
        "Angry",
        1.0,
    );
    world.face_mut(face).unwrap().lip_sync = Some(axcenity_core::face::LipSyncPlay {
        path: line,
        time: 0.0,
        speed: 1.0,
        sound: None,
        heard: false,
        weight: 1.0,
        target_weight: 1.0,
        fade: 0.1,
    });
    let mut motion = FaceMotion::new(7);
    let mut step = |world: &mut World| -> FaceLayers {
        let mut heads = std::collections::HashMap::new();
        let mut problems = Vec::new();
        let layers = face_layers(
            world,
            &assets,
            face,
            part,
            &model,
            &mut motion,
            Lookers {
                viewer: None,
                heads: &mut heads,
                around: None,
            },
            FaceDetail::at(FaceLod::Full, true),
            FRAME,
            &mut problems,
        )
        .unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        layers
    };
    let blink = face_control("Blink_Left").unwrap();
    let jaw = face_control("Jaw_Open").unwrap();
    let time = |world: &World| world.face(face).unwrap().lip_sync.as_ref().unwrap().time;

    // Held all over for two seconds: no blink, no lip sync, no brow or
    // head motion of the face's own, while the line keeps time.
    world.face_mut(face).unwrap().captured = Some(CaptureMask::ALL);
    for _ in 0..(2.0 / FRAME) as usize {
        let layers = step(&mut world);
        let controls = layers.compose(&rig, None, None);
        assert_eq!(controls[blink], 0.0, "no blink");
        assert!(layers.dialogue.cover.iter().all(|&c| c == 0.0));
        let procedural = &layers.procedural;
        assert_eq!(procedural.accent, crate::face_life::Accent::default());
        assert_eq!(procedural.brow, 0.0);
        assert_eq!(procedural.life.head_turn, glam::Vec3::ZERO);
        assert!(
            procedural
                .life
                .face
                .iter()
                .all(|&(_, amount)| amount == 0.0)
        );
    }
    assert!((time(&world) - 2.0).abs() < 1e-6, "{}", time(&world));

    // Only the mouth held: the eyes blink again, the mouth stays still.
    world.face_mut(face).unwrap().captured = Some(CaptureMask {
        mouth: 1.0,
        ..Default::default()
    });
    let mut blinked = 0.0f32;
    for _ in 0..(1.0 / FRAME) as usize {
        let layers = step(&mut world);
        blinked = blinked.max(layers.compose(&rig, None, None)[blink]);
        assert_eq!(layers.dialogue.cover[jaw], 0.0);
    }
    // (Liveliness varies how far a blink shuts.)
    assert!(blinked > 0.5, "{blinked}");

    // Let go: the line eases back in over the release, in step.
    world.face_mut(face).unwrap().captured = None;
    let half = (CAPTURE_RELEASE / 2.0 / FRAME).round() as usize;
    let mut cover = 0.0;
    for _ in 0..half {
        cover = step(&mut world).dialogue.cover[jaw];
    }
    assert!(cover > 0.3 && cover < 0.7, "halfway back: {cover}");
    for _ in 0..half + 1 {
        cover = step(&mut world).dialogue.cover[jaw];
    }
    assert!(cover > 0.99, "back: {cover}");
}

fn key(time: f64, value: Vec<f32>) -> PropertyKeyframe {
    PropertyKeyframe {
        id: format!("k{time}"),
        time,
        value,
        interp: Interp::Linear,
        easing: None,
        bezier: None,
    }
}

#[test]
fn a_clip_keying_the_face_holds_the_parts_it_moves_while_it_plays() {
    // A take's clip: the jaw opening and the brows up, and with `head`,
    // the head bone turning a little.
    let clip = |head: bool| {
        let mut clip = ClipFile::new(1.0);
        for (name, to) in [("Jaw_Open", 1.0), ("Brow_Raise_Left", 0.5)] {
            clip.tracks.push(PropertyTrack {
                id: name.into(),
                target: "FaceControls".into(),
                property: PropertyName::face(name).unwrap(),
                keys: vec![key(0.0, vec![0.0]), key(1.0, vec![to])],
            });
        }
        if head {
            let model = Assets::new(sample()).model_blocking(MESH).unwrap();
            let rig = model.rig.as_ref().unwrap();
            let bone = rig.bone("Head").unwrap();
            let rest = rig.bones[bone].rest;
            let turned = BoneTransform {
                rotation: rest.rotation * Quat::from_rotation_y(0.2),
                ..rest
            };
            clip.tracks.push(PropertyTrack {
                id: "head".into(),
                target: "Head".into(),
                property: PropertyName::Bone,
                keys: vec![
                    key(0.0, bone_numbers(&rest)),
                    key(1.0, bone_numbers(&turned)),
                ],
            });
        }
        clip
    };
    let root = std::env::temp_dir().join(format!(
        "axcenity-face-capture-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("assets/models/Humanoid")).unwrap();
    std::fs::copy(sample().join(MESH), root.join(MESH)).unwrap();
    for (name, head) in [("Face", false), ("FaceAndHead", true)] {
        let path = root.join(format!("assets/animations/{name}.anim.json"));
        crate::files::write_file(&path, &clip(head).to_json()).unwrap();
    }
    let assets = Assets::new(&root);

    let held = |clip: &str| {
        let mut world = World::new();
        let (part, face) = lively_humanoid(&mut world);
        let animator = world.create(ClassName::Animator).unwrap();
        world.set_parent(animator, Some(part)).unwrap();
        let animation = world.create(ClassName::Animation).unwrap();
        world
            .set_property(
                animation,
                "Clip",
                Value::String(format!("assets/animations/{clip}.anim.json")),
            )
            .unwrap();
        world.set_parent(animation, Some(animator)).unwrap();
        let track = world.load_animation(animator, animation).unwrap();
        let state = world.animation_track_mut(track).unwrap();
        state.playing = true;
        state.weight = 1.0;
        let mut animators = Animators::new();
        animators.update(&mut world, &assets, FRAME);
        assert_eq!(animators.take_errors(), Vec::<String>::new());
        let playing = world.face(face).unwrap().captured;
        world.animation_track_mut(track).unwrap().playing = false;
        for _ in 0..3 {
            animators.update(&mut world, &assets, FRAME);
        }
        (playing, world.face(face).unwrap().captured)
    };
    let (playing, stopped) = held("Face");
    let mask = playing.expect("a clip keying the face holds it");
    assert_eq!((mask.mouth, mask.brows), (1.0, 1.0));
    assert_eq!((mask.eyes, mask.gaze, mask.head), (0.0, 0.0, 0.0));
    assert_eq!(stopped, None, "stopped, it holds nothing");
    let (playing, _) = held("FaceAndHead");
    assert_eq!(playing.unwrap().head, 1.0, "the head too");
    let _ = std::fs::remove_dir_all(&root);
}
