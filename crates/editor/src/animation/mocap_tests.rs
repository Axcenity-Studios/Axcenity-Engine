//! The Mocap view: a headset's frames pose the character live, Record
//! waits for its start, Stop solves the take onto the character, and Save
//! writes the take file and a clip that plays it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axcenity_anim::{ClipFile, HumanBone, HumanoidMap};
use axcenity_assets::{Assets, BoneTransform, Rig};
use axcenity_core::{InstanceId, Value, World};
use axcenity_render::glam::{Quat, Vec3};
use axcenity_xr::{Headset, HeadsetInfo, Solver, TrackedFrame, Tracks, synth};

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
                body: false,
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
