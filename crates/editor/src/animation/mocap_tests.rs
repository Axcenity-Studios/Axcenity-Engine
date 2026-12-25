//! The Mocap view: a headset's frames pose the character live, Record
//! waits for its start, Stop solves the take onto the character, and Save
//! writes the take file and a clip that plays it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axcenity_anim::{ClipFile, Digit, HumanBone, HumanoidMap, Segment, Side};
use axcenity_assets::{Assets, BoneTransform, Rig};
use axcenity_core::{InstanceId, Value, World};
use axcenity_render::glam::{Quat, Vec3};
use axcenity_xr::hands::fingers;
use axcenity_xr::{
    HandJoint, HandSide, Headset, HeadsetInfo, Limb, Parts, Solver, TrackedFrame, Tracks, body,
    synth,
};

use super::mocap::{Mocap, Phase, Source, Start};
use super::*;

/// A headset fed by the test: whatever is pushed is polled next.
#[derive(Clone, Default)]
struct Feed(Arc<Mutex<Vec<TrackedFrame>>>);

impl Feed {
    fn push(&self, frames: impl IntoIterator<Item = TrackedFrame>) {
        self.0.lock().unwrap().extend(frames);
    }
}

impl Headset for Feed {
    fn info(&self) -> HeadsetInfo {
        HeadsetInfo {
            runtime: "Test".into(),
            system: "Test headset".into(),
            tracks: Tracks {
                head: true,
                hands: true,
                fingers: true,
                body: true,
                controllers: false,
            },
        }
    }

    fn poll(&mut self) -> Vec<TrackedFrame> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

/// A project with the default human and its character in a world.
fn character(test: &str) -> (PathBuf, Assets, World, InstanceId) {
    let root = std::env::temp_dir().join(format!("axcenity-mocap-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    axcenity_project::add_default_humanoid(&root).unwrap();
    let assets = Assets::new(&root);
    let mut world = World::new();
    let model =
        axcenity_project::default_character(&mut world, axcenity_core::Vector3::new(0.0, 0.0, 0.0));
    let workspace = world.workspace();
    world.set_parent(model, Some(workspace)).unwrap();
    let body = character_body(&world, &assets, model).unwrap();
    (root, assets, world, body)
}

/// A solver for the body's own rig, to make frames from poses with.
fn solver_for(assets: &Assets, world: &World, body: InstanceId) -> Solver {
    let mesh = world
        .get(body)
        .unwrap()
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    let rig: Rig = assets
        .model_blocking(&mesh)
        .unwrap()
        .rig
        .clone()
        .unwrap()
        .as_ref()
        .clone();
    let map = HumanoidMap::detect(&rig.bones);
    Solver::new(rig, map).unwrap()
}

/// The rest pose with the left arm swung out from the side.
fn arm_out(solver: &Solver) -> Vec<BoneTransform> {
    let rig = solver.rig();
    let map = HumanoidMap::detect(&rig.bones);
    let mut pose = solver.rest_pose();
    let upper = map.get(HumanBone::LeftUpperArm).unwrap();
    pose[upper].rotation = Quat::from_rotation_z(0.9) * pose[upper].rotation;
    pose
}

fn hand_at(rig: &Rig, pose: &[BoneTransform], role: HumanBone) -> Vec3 {
    let map = HumanoidMap::detect(&rig.bones);
    rig.world(pose)[map.get(role).unwrap()].w_axis.truncate()
}

/// `count` frames of `pose`, `step` seconds apart from `from`.
fn frames(
    solver: &Solver,
    pose: &[BoneTransform],
    from: f64,
    count: usize,
    step: f64,
) -> Vec<TrackedFrame> {
    (0..count)
        .map(|i| synth::frame(solver, pose, from + i as f64 * step))
        .collect()
}

#[test]
fn the_character_copies_the_headset_and_a_recording_saves_as_a_take_and_its_clip() {
    let (root, assets, world, body) = character("record");
    let solver = solver_for(&assets, &world, body);
    let rest = solver.rest_pose();
    let out = arm_out(&solver);
    let rig = solver.rig().clone();

    let mut mocap = Mocap::default();
    mocap.follow(&world, &assets, Some(body));
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    assert!(mocap.tracking());

    // Standing at rest calibrates; then the arm goes out and the
    // character's follows.
    feed.push(frames(&solver, &rest, 0.0, 3, 1.0 / 60.0));
    mocap.update(0.0);
    feed.push(frames(&solver, &out, 0.05, 3, 1.0 / 60.0));
    mocap.update(0.1);
    let live = mocap.pose_now(0.1).unwrap();
    let rest_hand = hand_at(&rig, &rest, HumanBone::LeftHand);
    let live_hand = hand_at(&rig, &live, HumanBone::LeftHand);
    let wanted = hand_at(&rig, &out, HumanBone::LeftHand);
    assert!(
        live_hand.distance(rest_hand) > 0.2,
        "the live hand didn't move"
    );
    assert!(
        live_hand.distance(wanted) < 0.03,
        "{} from the arm's hand",
        live_hand.distance(wanted)
    );

    // Record counts down three seconds before it keeps anything.
    mocap.start = Start::Countdown;
    mocap.record(1.0);
    assert!(matches!(mocap.phase, Phase::Counting { .. }));
    feed.push(frames(&solver, &rest, 0.2, 10, 0.1));
    mocap.update(2.0);
    assert!(matches!(mocap.phase, Phase::Counting { .. }));
    mocap.update(4.0);
    assert_eq!(mocap.phase, Phase::Recording);
    // A second of the arm going out and back.
    feed.push((0..=60).map(|i| {
        let pose = if (15..45).contains(&i) { &out } else { &rest };
        synth::frame(&solver, pose, 5.0 + f64::from(i) / 60.0)
    }));
    mocap.update(5.0);
    mocap.stop(6.0).unwrap();
    assert_eq!(mocap.phase, Phase::Idle);
    // It plays on the character: half way through, the arm is out.
    let playing = mocap.pose_now(6.5).unwrap();
    assert!(hand_at(&rig, &playing, HumanBone::LeftHand).distance(wanted) < 0.05);

    // Save writes the take and a clip of it, as one undo step, and the
    // clip plays the take from the file.
    mocap.name = "Arm out".into();
    mocap.also_other_hand = true;
    let mut actions = Vec::new();
    let clips = mocap.save(&root, &mut actions).unwrap();
    assert_eq!(
        clips,
        [
            "assets/animations/Mocap/Arm out.anim.json",
            "assets/animations/Mocap/Arm out mirrored.anim.json"
        ]
    );
    assert!(
        matches!(&actions[..], [StudioAction::RecordFiles { label, files, .. }] if label == "Record Arm out" && files.len() == 2)
    );
    let clip =
        ClipFile::from_json(&std::fs::read_to_string(root.join(&clips[0])).unwrap()).unwrap();
    let link = clip.link.as_ref().unwrap();
    assert_eq!(link.source, "assets/mocap/Arm out.xrtake");
    assert_eq!(link.take, "Arm out");
    let takes = assets.takes(&link.source).unwrap();
    assert_eq!(takes[0].name, "Arm out");
    assert!((takes[0].duration - 1.0).abs() < 0.05);
    assert!(root.join("assets/mocap/Arm out mirrored.xrtake").is_file());
    assert!(mocap.recorded.is_none());
    assert_eq!(mocap.saved, clips);
    // Opening the clip previews it on a model, never on the take file
    // itself (a take holds motion only, so reading it as a model fails).
    let _ = assets.take_errors();
    let models = vec![
        "assets/mocap/Arm out.xrtake".to_owned(),
        "assets/models/Humanoid/Humanoid.glb".to_owned(),
    ];
    let doc = super::clip_editor::ClipDoc::open(clips[0].clone(), clip.clone(), &assets, &models);
    assert_ne!(
        doc.preview_model.as_deref(),
        Some("assets/mocap/Arm out.xrtake")
    );
    let errors = assets.take_errors();
    assert!(errors.iter().all(|e| !e.contains(".xrtake")), "{errors:?}");

    // Saving the same name again doesn't overwrite: a number goes after it,
    // as for every clip.
    mocap.record(10.0);
    mocap.update(13.5);
    feed.push(frames(&solver, &out, 20.0, 30, 1.0 / 30.0));
    mocap.update(14.0);
    mocap.stop(15.0).unwrap();
    mocap.also_other_hand = false;
    let again = mocap.save(&root, &mut actions).unwrap();
    assert_eq!(again, ["assets/animations/Mocap/Arm out2.anim.json"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn raised_hands_start_the_countdown_and_stop_without_frames_says_so() {
    let (root, assets, world, body) = character("hands-up");
    let solver = solver_for(&assets, &world, body);
    let rest = solver.rest_pose();
    let mut mocap = Mocap::default();
    mocap.follow(&world, &assets, Some(body));
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    mocap.start = Start::HandsUp;
    mocap.record(0.0);

    // No hands: it keeps waiting.
    let mut handless = synth::frame(&solver, &rest, 0.0);
    handless.hands = [None, None];
    feed.push([handless]);
    mocap.update(0.5);
    mocap.update(3.0);
    assert!(matches!(mocap.phase, Phase::WaitingForHands { .. }));
    // Both hands up for a second: the countdown begins.
    feed.push([synth::frame(&solver, &rest, 1.0)]);
    mocap.update(4.0);
    feed.push([synth::frame(&solver, &rest, 1.1)]);
    mocap.update(5.1);
    assert!(matches!(mocap.phase, Phase::Counting { at } if (at - 8.1).abs() < 1e-9));

    // Stopping a recording with nothing in it says so.
    mocap.update(8.2);
    assert_eq!(mocap.phase, Phase::Recording);
    let err = mocap.stop(9.0).unwrap_err();
    assert!(err.contains("Nothing was recorded"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_mocap_view_draws_its_headset_check_and_record_section() {
    let (root, assets, world, body) = character("draw");
    let solver = solver_for(&assets, &world, body);
    let mut mocap = Mocap::default();
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    feed.push([synth::frame(&solver, &solver.rest_pose(), 0.0)]);
    let mut output = Output::default();
    let mut draw = |mocap: &mut Mocap, ui: &mut egui::Ui| {
        let mut actions = Vec::new();
        mocap.show(
            ui,
            &root,
            &assets,
            None,
            &world,
            Some(body),
            &mut output,
            &mut actions,
        );
    };
    let ctx = theme::test_context();
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 640.0),
            )),
            ..Default::default()
        };
        let _ = theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| draw(&mut mocap, ui));
        });
    }
    assert!(mocap.solver_rig().is_some());
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &PathBuf::from(folder).join("mocap-view.png"),
            egui::vec2(900.0, 640.0),
            vec![Vec::new(); 2],
            |ui| {
                feed.push([synth::frame(&solver, &solver.rest_pose(), 0.0)]);
                draw(&mut mocap, ui);
            },
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// `frame` with each hand's fingertips bent `drop` metres down.
fn spread(mut frame: TrackedFrame, drop: f32) -> TrackedFrame {
    for hand in frame.hands.iter_mut().flatten() {
        for tip in [
            HandJoint::ThumbTip,
            HandJoint::IndexTip,
            HandJoint::MiddleTip,
            HandJoint::RingTip,
            HandJoint::LittleTip,
        ] {
            hand.joints[tip as usize].position.y -= drop;
        }
    }
    frame
}

#[test]
fn a_locked_grip_holds_through_a_recording_and_lost_hands_are_listed() {
    let (root, assets, world, body) = character("grip");
    let solver = solver_for(&assets, &world, body);
    let rest = solver.rest_pose();
    let mut mocap = Mocap::default();
    mocap.follow(&world, &assets, Some(body));
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    feed.push(frames(&solver, &rest, 0.0, 3, 1.0 / 60.0));
    mocap.update(0.0);

    // Lock the left hand's index and middle fingers as they are now.
    mocap.set_lock_fingers(HandSide::Left, fingers::INDEX | fingers::MIDDLE);
    assert_eq!(mocap.toggle_lock(HandSide::Left), Ok(true));
    mocap.start = Start::Countdown;
    mocap.record(1.0);
    mocap.update(4.5);
    assert_eq!(mocap.phase, Phase::Recording);
    // A second of spread fingers; for the middle third the left hand is
    // out of view (the runtime guesses).
    feed.push((0..=60).map(|i| {
        let mut frame = spread(
            synth::frame(&solver, &rest, 5.0 + f64::from(i) / 60.0),
            0.03,
        );
        if (20..40).contains(&i) {
            frame.hands[0].as_mut().unwrap().tracked = 0;
        }
        frame
    }));
    mocap.update(5.0);
    // Unlocked half way, by pinching the right hand's thumb and little
    // finger for half a second.
    let pinch = |time: f64| {
        let mut frame = spread(synth::frame(&solver, &rest, time), 0.03);
        let hand = frame.hands[1].as_mut().unwrap();
        hand.joints[HandJoint::ThumbTip as usize].position = hand.position(HandJoint::LittleTip);
        frame
    };
    feed.push([pinch(6.05)]);
    mocap.update(5.5);
    assert!(mocap.locks.locked[0], "a short pinch does nothing");
    feed.push([pinch(6.1)]);
    mocap.update(6.1);
    assert!(
        !mocap.locks.locked[0],
        "a held pinch unlocks the other hand"
    );
    feed.push(frames(&solver, &rest, 6.2, 30, 1.0 / 60.0));
    mocap.update(6.3);
    mocap.stop(7.0).unwrap();

    let settings = &mocap.recorded.as_ref().unwrap().settings;
    assert_eq!(settings.locks.len(), 1);
    let lock = &settings.locks[0];
    assert_eq!(lock.side, HandSide::Left);
    assert_eq!(lock.fingers, fingers::INDEX | fingers::MIDDLE);
    assert_eq!(lock.from, 0.0);
    assert!((lock.to - 1.1).abs() < 0.02, "unlocked at {}", lock.to);
    // The left hand was lost from 20/60 s to 39/60 s and blended over.
    assert_eq!(settings.gaps.len(), 1);
    let gap = settings.gaps[0];
    assert_eq!(gap.side, HandSide::Left);
    assert!((gap.from - 20.0 / 60.0).abs() < 0.01 && (gap.to - 39.0 / 60.0).abs() < 0.01);

    // In the take, the locked index finger keeps its captured (resting)
    // shape while the spread ring finger follows the headset.
    let rig = solver.rig();
    let recorded = mocap.recorded.as_ref().unwrap();
    let mut pose = solver.rest_pose();
    recorded.take.sample(0.5, &recorded.binding, rig, &mut pose);
    let map = HumanoidMap::detect(&rig.bones);
    let bone = |digit| {
        map.get(HumanBone::Finger(Side::Left, digit, Segment::Distal))
            .unwrap()
    };
    let turned = |bone: usize| pose[bone].rotation.angle_between(rest[bone].rotation);
    assert!(
        turned(bone(Digit::Index)) < 0.05,
        "{}",
        turned(bone(Digit::Index))
    );
    assert!(
        turned(bone(Digit::Ring)) > 0.1,
        "{}",
        turned(bone(Digit::Ring))
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_fingers_only_take_keys_just_the_fingers() {
    let (root, assets, world, body) = character("fingers");
    let solver = solver_for(&assets, &world, body);
    let rest = solver.rest_pose();
    let mut mocap = Mocap::default();
    mocap.follow(&world, &assets, Some(body));
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    mocap.parts = Parts {
        body: false,
        fingers: true,
        legs: false,
    };
    mocap.record(0.0);
    mocap.update(3.5);
    feed.push(frames(&solver, &rest, 4.0, 30, 1.0 / 30.0));
    mocap.update(4.0);
    mocap.stop(5.0).unwrap();
    let take = &mocap.recorded.as_ref().unwrap().take;
    let fingers = solver.finger_bone_names();
    assert_eq!(take.tracks.len(), fingers.len());
    assert!(
        take.tracks
            .iter()
            .all(|track| fingers.contains(&track.bone.as_str()))
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_captured_grip_saves_to_the_pose_library_as_finger_bones() {
    let (root, assets, world, body) = character("grip-pose");
    let solver = solver_for(&assets, &world, body);
    let rest = solver.rest_pose();
    let mut mocap = Mocap::default();
    mocap.follow(&world, &assets, Some(body));
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    let mut actions = Vec::new();
    let err = mocap
        .save_grip(&root, HandSide::Left, "Pistol", &mut actions)
        .unwrap_err();
    assert!(err.contains("capture"), "{err}");
    feed.push([spread(synth::frame(&solver, &rest, 0.0), 0.03)]);
    mocap.update(0.0);
    assert_eq!(mocap.toggle_lock(HandSide::Left), Ok(true));
    let path = mocap
        .save_grip(&root, HandSide::Left, "Pistol", &mut actions)
        .unwrap();
    assert_eq!(path, "assets/animations/Poses/Hands/Pistol.anim.json");
    let clip = ClipFile::from_json(&std::fs::read_to_string(root.join(&path)).unwrap()).unwrap();
    // The left hand's 15 finger bones, keyed once.
    assert_eq!(clip.tracks.len(), 15);
    assert!(clip.tracks.iter().all(|track| track.keys.len() == 1));
    // Only the left hand's: none of the right's.
    assert!(
        clip.tracks
            .iter()
            .all(|track| !track.target.contains("Right"))
    );
    assert!(
        matches!(&actions[..], [StudioAction::RecordFiles { label, .. }] if label == "Save grip Pistol")
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_tracked_body_moves_the_legs_and_a_locked_leg_is_kept_with_the_take() {
    let (root, assets, world, body_part) = character("body");
    let solver = solver_for(&assets, &world, body_part);
    let rig = solver.rig().clone();
    let map = HumanoidMap::detect(&rig.bones);
    let rest = solver.rest_pose();
    let mut knee_up = rest.clone();
    let thigh = map.get(HumanBone::LeftUpperLeg).unwrap();
    knee_up[thigh].rotation = Quat::from_rotation_x(-1.0) * knee_up[thigh].rotation;
    let mut mocap = Mocap::default();
    mocap.follow(&world, &assets, Some(body_part));
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    // Standing: the live character copies a raised knee.
    feed.push([body::synth_frame(&solver, &rest, 0.0)]);
    mocap.update(0.0);
    feed.push([body::synth_frame(&solver, &knee_up, 0.05)]);
    mocap.update(0.1);
    let foot = HumanBone::LeftFoot;
    let live = mocap.pose_now(0.1).unwrap();
    let off = hand_at(&rig, &live, foot).distance(hand_at(&rig, &knee_up, foot));
    assert!(off < 0.05, "the live foot is {off} m off");

    // Lock the left leg up, record a second standing, then unlock.
    assert_eq!(mocap.toggle_limb(Limb::LeftLeg), Ok(true));
    mocap.record(1.0);
    mocap.update(4.5);
    feed.push(frames_with_body(&solver, &rest, 5.0, 61));
    mocap.update(5.0);
    mocap.stop(6.0).unwrap();
    let recorded = mocap.recorded.as_ref().unwrap();
    assert_eq!(recorded.settings.limb_locks.len(), 1);
    assert_eq!(recorded.settings.limb_locks[0].limb, Limb::LeftLeg);
    // In the take the left foot stays up although the wearer stood.
    let mut pose = solver.rest_pose();
    recorded
        .take
        .sample(0.5, &recorded.binding, &rig, &mut pose);
    let off = hand_at(&rig, &pose, foot).distance(hand_at(&rig, &knee_up, foot));
    assert!(off < 0.05, "the locked foot is {off} m off");
    let _ = std::fs::remove_dir_all(&root);
}

fn frames_with_body(
    solver: &Solver,
    pose: &[BoneTransform],
    from: f64,
    count: usize,
) -> Vec<TrackedFrame> {
    (0..count)
        .map(|i| body::synth_frame(solver, pose, from + i as f64 / 60.0))
        .collect()
}

/// `frame` with the right controller's `buttons` held (A is
/// `buttons::PRIMARY`) and the left's `left`.
fn pressing(mut frame: TrackedFrame, right: u32, left: u32) -> TrackedFrame {
    use axcenity_xr::Controller;
    frame.controllers = [left, right].map(|buttons| {
        Some(Controller {
            buttons,
            ..Controller::default()
        })
    });
    frame
}

#[test]
fn controller_buttons_record_stop_calibrate_and_save_from_the_headset() {
    use axcenity_xr::frame::buttons::{PRIMARY, SECONDARY};
    use axcenity_xr::hud::Tone;
    let (root, assets, world, body) = character("buttons");
    let solver = solver_for(&assets, &world, body);
    let rest = solver.rest_pose();
    let mut mocap = Mocap::default();
    mocap.follow(&world, &assets, Some(body));
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    let mut output = Output::default();
    let mut actions = Vec::new();
    let mut step = |mocap: &mut Mocap, frame: TrackedFrame, now: f64| {
        feed.push([frame]);
        mocap.update(now);
        mocap.run_commands(&root, now, &mut output, &mut actions);
    };
    let still = |time: f64| synth::frame(&solver, &rest, time);

    step(&mut mocap, still(0.0), 0.0);
    assert_eq!(mocap.panel_view(0.0).title, "Ready");
    // B: calibrate after a countdown.
    step(&mut mocap, pressing(still(0.1), SECONDARY, 0), 0.1);
    let view = mocap.panel_view(0.2);
    assert_eq!(view.title, "Calibrating");
    assert_eq!(view.big.as_deref(), Some("3"));
    step(&mut mocap, still(0.2), 3.2);
    assert_eq!(mocap.panel_view(3.2).title, "Calibrated");

    // A: the countdown, then recording; holding A doesn't stop it.
    step(&mut mocap, pressing(still(0.3), PRIMARY, 0), 4.0);
    assert!(matches!(mocap.phase, Phase::Counting { .. }));
    step(&mut mocap, pressing(still(0.4), PRIMARY, 0), 7.1);
    assert_eq!(mocap.phase, Phase::Recording);
    for i in 0..30 {
        step(
            &mut mocap,
            still(0.5 + f64::from(i) / 30.0),
            7.2 + f64::from(i) / 30.0,
        );
    }
    let view = mocap.panel_view(8.0);
    assert!(view.title.starts_with("Recording 0:0"), "{}", view.title);
    assert_eq!(view.tone, Tone::Recording);
    // A again: stop.
    step(&mut mocap, pressing(still(1.6), PRIMARY, 0), 8.5);
    assert_eq!(mocap.phase, Phase::Idle);
    assert!(mocap.recorded.is_some());
    assert!(mocap.panel_view(8.5).title.starts_with("Recorded"));

    // Y mirrors, X saves.
    step(&mut mocap, pressing(still(1.7), 0, SECONDARY), 9.0);
    assert!(mocap.mirror);
    step(&mut mocap, pressing(still(1.8), 0, PRIMARY), 9.5);
    assert!(mocap.recorded.is_none());
    assert_eq!(mocap.saved, ["assets/animations/Mocap/Take.anim.json"]);
    assert_eq!(mocap.panel_view(9.6).title, "Saved Take");
    let _ = std::fs::remove_dir_all(&root);
}

/// The rest pose with both arms reaching forward and in, the hands
/// together in front of the chest.
fn hands_ahead(solver: &Solver) -> Vec<BoneTransform> {
    let rig = solver.rig();
    let map = HumanoidMap::detect(&rig.bones);
    let mut pose = solver.rest_pose();
    let rest = solver.viewpoints(&pose);
    let left = Vec3::Y.cross(rest.facing);
    for (upper, lower, out) in [
        (HumanBone::LeftUpperArm, HumanBone::LeftLowerArm, left),
        (HumanBone::RightUpperArm, HumanBone::RightLowerArm, -left),
    ] {
        let (bone, elbow) = (map.get(upper).unwrap(), map.get(lower).unwrap());
        let world = rig.world(&pose);
        let at = |b: usize| world[b].w_axis.truncate();
        let along = (at(elbow) - at(bone)).normalize();
        let wanted = (rest.facing * 0.8 - Vec3::Y * 0.45 - out * 0.4).normalize();
        let parent = rig.bones[bone]
            .parent
            .map_or(Quat::IDENTITY, |p| Quat::from_mat4(&world[p]).normalize());
        let swing = Quat::from_rotation_arc(along, wanted);
        pose[bone].rotation = (parent.inverse() * swing * parent * pose[bone].rotation).normalize();
    }
    pose
}

/// The headset's panel shows the character as the editor draws it: its
/// hands from its eyes and its body in a mirror. Needs a GPU (lavapipe
/// will do); skipped without one.
#[test]
fn the_headset_pictures_draw_the_character() {
    let instance = axcenity_render::adapters::instance();
    let Some((device, queue)) =
        pollster::block_on(axcenity_render::adapters::adapter(&instance, None))
            .ok()
            .and_then(|adapter| {
                pollster::block_on(adapter.request_device(&Default::default())).ok()
            })
    else {
        eprintln!("no GPU: skipped");
        return;
    };
    let (_root, assets, world, body) = character("pictures");
    let solver = solver_for(&assets, &world, body);
    let mut mocap = Mocap::default();
    mocap.follow(&world, &assets, Some(body));
    let feed = Feed::default();
    mocap.connect_to(Source::Other(Box::new(feed.clone())));
    feed.push(frames(&solver, &hands_ahead(&solver), 0.0, 3, 1.0 / 60.0));
    mocap.update(0.0);

    // The renderer is made on another thread first.
    let started = std::time::Instant::now();
    let mut now = 0.0;
    loop {
        mocap.stage_preview(&assets, now);
        if mocap.draw_pictures_with(&assets, &device, &queue, now) {
            break;
        }
        assert!(started.elapsed().as_secs() < 600, "no pictures drawn");
        std::thread::sleep(std::time::Duration::from_millis(100));
        now += 0.2;
    }
    let (hands, body) = mocap.pictures().unwrap();
    assert_eq!([hands.width, hands.height], axcenity_xr::hud::HANDS_PICTURE);
    assert_eq!([body.width, body.height], axcenity_xr::hud::BODY_PICTURE);
    // Not a blank picture: the character and floor give many colours.
    let colours = |image: &axcenity_xr::hud::Image| {
        image
            .pixels
            .chunks_exact(4)
            .map(|px| [px[0] >> 3, px[1] >> 3, px[2] >> 3])
            .collect::<std::collections::HashSet<_>>()
            .len()
    };
    assert!(colours(&hands) > 40, "hands: {} colours", colours(&hands));
    assert!(colours(&body) > 40, "body: {} colours", colours(&body));
    // Too soon for another picture.
    assert!(!mocap.draw_pictures_with(&assets, &device, &queue, now + 0.01));
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        for (name, image) in [("headset-hands", &hands), ("headset-body", &body)] {
            image::save_buffer(
                std::path::Path::new(&folder).join(format!("{name}.png")),
                &image.pixels,
                image.width,
                image.height,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        let panel = axcenity_xr::hud::draw_panel(&mocap.panel_view(now));
        image::save_buffer(
            std::path::Path::new(&folder).join("headset-panel.png"),
            &panel.pixels,
            panel.width,
            panel.height,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}

/// A face take of `frames` pictures (none tracked) with Jaw_Open going up
/// to 1 and back, the head turned to the left half way.
fn face_take(frames: usize) -> axcenity_facecap::FaceTake {
    use axcenity_facecap::{Calibration, FaceRecorded, FaceTake, SolverOptions, TakeFrame};
    let n = axcenity_facecap::calibrate::GEOMETRIC + axcenity_facecap::BLENDSHAPE_NAMES.len();
    let calibration = Calibration::from_neutral(
        axcenity_facecap::calibrate::Signals(vec![0.0; n]),
        Quat::IDENTITY,
    );
    let frames = (0..frames)
        .map(|i| TakeFrame {
            time: 10.0 + i as f64 / 30.0,
            face: None,
        })
        .collect();
    let mut take = FaceTake::solve(
        "Face",
        FaceRecorded::default(),
        frames,
        calibration,
        SolverOptions::default(),
    );
    let jaw = take.control("Jaw_Open").unwrap();
    let count = take.solved.len();
    for (i, frame) in take.solved.iter_mut().enumerate() {
        let t = i as f32 / (count - 1) as f32;
        frame.controls[jaw] = 1.0 - (2.0 * t - 1.0).abs();
        frame.head = Quat::from_rotation_y(0.4 * frame.controls[jaw]);
    }
    take
}

#[test]
fn a_face_take_keys_the_face_controls_that_move_and_the_head() {
    use super::mocap::face::{FACE_TARGET, Parts, face_clip};
    let (root, assets, world, body) = character("face-clip");
    let solver = solver_for(&assets, &world, body);
    let rig = solver.rig().clone();
    let map = HumanoidMap::detect(&rig.bones);
    let turn = axcenity_anim::HeadTurn::bind(&rig, &map).unwrap();
    let take = face_take(31);
    let clip = face_clip(&take, Parts::default(), Some((&rig, &turn)));
    assert!((clip.duration - 1.0).abs() < 1e-6);
    let jaw = clip
        .tracks
        .iter()
        .find(|t| t.property == axcenity_anim::files::PropertyName::face("Jaw_Open").unwrap())
        .expect("Jaw_Open moves, so it's keyed");
    assert_eq!(jaw.target, FACE_TARGET);
    // A straight rise and fall needs only its corners.
    assert_eq!(jaw.keys.len(), 3, "{:?}", jaw.keys);
    assert!((jaw.keys[1].value[0] - 1.0).abs() < 1e-6);
    // Controls that never move get no track; the head and neck do.
    let faces = clip.tracks.iter().filter(|t| t.property.is_face()).count();
    assert_eq!(faces, 1);
    let bones: Vec<&str> = clip
        .tracks
        .iter()
        .filter(|t| !t.property.is_face())
        .map(|t| t.target.as_str())
        .collect();
    assert_eq!(bones.len(), 2, "{bones:?}");
    assert!(bones.iter().any(|path| path.ends_with("Head")), "{bones:?}");
    // Without the mouth or the head, neither is keyed.
    let parts = Parts {
        mouth: false,
        head: false,
        ..Parts::default()
    };
    assert!(
        face_clip(&take, parts, Some((&rig, &turn)))
            .tracks
            .is_empty()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_face_camera_shows_the_face_on_the_character_and_saves_a_take_and_its_clip() {
    use super::mocap::Kind;
    let (root, assets, mut world, body) = character("face-camera");
    let mut mocap = Mocap::default();
    mocap.kind = Kind::FaceCamera;
    mocap.face.open();
    let take = face_take(31);
    mocap.face.use_calibration(take.calibration.clone());
    mocap.face.recorded = Some((take, 0.0));
    let mut output = Output::default();
    let mut actions = Vec::new();
    let ctx = theme::test_context();
    let mut draw = |mocap: &mut Mocap, world: &World, now: f64| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 640.0),
            )),
            time: Some(now),
            ..Default::default()
        };
        let _ = theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                mocap.show(
                    ui,
                    &root,
                    &assets,
                    None,
                    world,
                    Some(body),
                    &mut output,
                    &mut actions,
                );
            });
        });
    };
    // What the face moves: the blend shapes and the bones (jaw, eyes, head).
    let face_of = |mocap: &mut Mocap| {
        let posed = mocap.preview_poses(&assets)[&body].clone();
        (posed.morph_weights().to_vec(), posed.joints().to_vec())
    };
    // At the start the jaw is shut; half way through it's open (the head
    // kept still, so only the face moves it).
    mocap.face.parts.head = false;
    draw(&mut mocap, &world, 0.0);
    let shut = face_of(&mut mocap);
    draw(&mut mocap, &world, 0.5);
    let open = face_of(&mut mocap);
    assert_ne!(shut, open, "the face doesn't change on the character");
    // With the head, it turns too.
    mocap.face.parts.head = true;
    draw(&mut mocap, &world, 0.5);
    assert_ne!(face_of(&mut mocap).1, open.1, "the head doesn't turn");
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &PathBuf::from(folder).join("mocap-face-camera.png"),
            egui::vec2(900.0, 640.0),
            vec![Vec::new(); 2],
            |ui| {
                mocap.show(
                    ui,
                    &root,
                    &assets,
                    None,
                    &world,
                    Some(body),
                    &mut Output::default(),
                    &mut Vec::new(),
                );
            },
        );
    }

    // Save writes the face take and a clip keying the FaceControls, which
    // opens the jaw on a character that has one.
    mocap.face.name = "Smile".into();
    let rig = mocap.solver_rig().cloned();
    let clip_path = mocap.face.save(&root, rig.as_ref(), &mut actions).unwrap();
    assert_eq!(clip_path, "assets/animations/Mocap/Smile.anim.json");
    let take = axcenity_facecap::FaceTake::from_bytes(
        &std::fs::read(root.join("assets/mocap/Smile.facetake")).unwrap(),
    )
    .unwrap();
    assert_eq!(take.name, "Smile");
    assert_eq!(take.frames.len(), 31);
    let clip = axcenity_anim::PropertyClip::from_file(
        ClipFile::from_json(&std::fs::read_to_string(root.join(&clip_path)).unwrap()).unwrap(),
    )
    .unwrap();
    let face = world
        .create(axcenity_core::ClassName::FaceControls)
        .unwrap();
    world.set_parent(face, Some(body)).unwrap();
    let mut applied = axcenity_anim::Applied::default();
    axcenity_anim::apply_evaluated(&mut world, body, &clip.evaluate(0.5), &mut applied);
    let jaw = world
        .get(face)
        .unwrap()
        .property("Jaw_Open")
        .and_then(Value::as_number);
    assert!(jaw.is_some_and(|v| (v - 1.0).abs() < 1e-3), "{jaw:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A Live Link Face packet with ARKit's `weights` set (the rest 0).
fn live_link_packet(weights: &[(&str, f32)]) -> Vec<u8> {
    let mut p = vec![6u8];
    for text in ["test-phone", "iPhone"] {
        p.extend((text.len() as u32).to_be_bytes());
        p.extend(text.as_bytes());
    }
    for n in [1u32, 0, 60, 1] {
        p.extend(n.to_be_bytes());
    }
    p.push(61);
    let mut values = [0.0f32; 61];
    for (name, v) in weights {
        values[axcenity_facecap::live_link::shape(name).unwrap()] = *v;
    }
    for v in values {
        p.extend(v.to_be_bytes());
    }
    p
}

#[test]
fn the_iphone_depth_camera_takes_a_resting_face_and_records_a_take() {
    use super::mocap::Kind;
    let (root, assets, world, body) = character("face-phone");
    let mut mocap = Mocap::default();
    mocap.kind = Kind::FaceCamera;
    mocap.face.open();
    // A port nothing else uses, for the pretend phone to send to.
    let port = std::net::UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    mocap.face.listen_on(port);
    let phone = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut now = 0.0;
    let mut send = |mocap: &mut Mocap, jaw: f32, frames: usize| {
        for _ in 0..frames {
            phone
                .send_to(
                    &live_link_packet(&[("jawOpen", jaw), ("mouthSmileLeft", 0.1)]),
                    ("127.0.0.1", port),
                )
                .unwrap();
            std::thread::sleep(std::time::Duration::from_millis(17));
            now += 1.0 / 60.0;
            mocap.face.update(now);
        }
        now
    };
    // Its resting face first: the smile it holds still counts as rest.
    send(&mut mocap, 0.0, 5);
    assert!(mocap.face.filming());
    mocap.face.hold_still();
    send(&mut mocap, 0.0, 120);
    let neutral = mocap.face.phone_neutral().expect("the resting face taken");
    assert!((neutral.get("mouthSmileLeft") - 0.1).abs() < 1e-5);
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &PathBuf::from(folder).join("mocap-face-phone.png"),
            egui::vec2(900.0, 640.0),
            vec![Vec::new(); 2],
            |ui| {
                mocap.show(
                    ui,
                    &root,
                    &assets,
                    None,
                    &world,
                    Some(body),
                    &mut Output::default(),
                    &mut Vec::new(),
                );
            },
        );
    }
    // Record the jaw opening.
    let at = send(&mut mocap, 0.0, 1);
    mocap.face.record(at).unwrap();
    send(&mut mocap, 0.0, (3.2 * 60.0) as usize);
    let at = send(&mut mocap, 0.8, 30);
    mocap.face.finish_recording(at);
    let (take, _) = mocap.face.recorded.clone().expect("a take recorded");
    assert!(take.depth.is_some(), "a depth camera's take");
    let jaw = take.control("Jaw_Open").unwrap();
    let smile = take.control("Mouth_Smile_Left").unwrap();
    let last = take.solved.last().unwrap();
    assert!(
        (last.controls[jaw] - 0.8).abs() < 1e-5,
        "{}",
        last.controls[jaw]
    );
    assert!(last.controls[smile] < 1e-5, "the rest's smile taken out");

    mocap.face.name = "Phone".into();
    let clip_path = mocap.face.save(&root, None, &mut Vec::new()).unwrap();
    let saved = axcenity_facecap::FaceTake::from_bytes(
        &std::fs::read(root.join("assets/mocap/Phone.facetake")).unwrap(),
    )
    .unwrap();
    assert_eq!(saved.depth, take.depth);
    let clip =
        ClipFile::from_json(&std::fs::read_to_string(root.join(&clip_path)).unwrap()).unwrap();
    assert!(
        clip.tracks
            .iter()
            .any(|t| t.property == axcenity_anim::files::PropertyName::face("Jaw_Open").unwrap()),
        "the clip keys the jaw"
    );
    mocap.face.stop();
    assert!(!mocap.face.filming());
}
