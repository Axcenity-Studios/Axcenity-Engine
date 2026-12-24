use std::path::Path;

use axcenity_anim::{Digit, HumanBone, HumanoidMap, Segment, Side};
use axcenity_assets::{
    BoneTransform, ModelFormat, Pick, Rig, XrRecorded, XrTakeFile, load_models, load_xr_takes,
};
use glam::{Quat, Vec3};

use crate::frame::{RAW_LAYOUT, RAW_STRIDE, pack_all, unpack_all};
use crate::solve::{position, rotation, set_world_rotation};
use crate::*;

/// The engine's own human base (CC0, `assets/characters/human`).
fn human() -> Rig {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human/Humanoid.glb");
    let bytes = std::fs::read(file).unwrap();
    let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
    let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
    models[0].rig.clone().unwrap().as_ref().clone()
}

pub(crate) fn solver() -> Solver {
    let rig = human();
    let map = HumanoidMap::detect(&rig.bones);
    Solver::new(rig, map).unwrap()
}

/// Turns `role`'s bone by `turn` in the file's space, its children with it.
pub(crate) fn turn(solver: &Solver, pose: &mut [BoneTransform], role: HumanBone, turn: Quat) {
    let bone = solver.bone(role).unwrap();
    let world = solver.rig.world(pose);
    set_world_rotation(
        &solver.rig,
        pose,
        &world,
        bone,
        turn * rotation(&world[bone]),
    );
}

/// A pose with the head turned, both arms raised and bent, the hands
/// twisted and every finger curled by its own amount.
pub(crate) fn busy_pose(solver: &Solver, amount: f32) -> Vec<BoneTransform> {
    let mut pose = solver.rest_pose();
    turn(
        solver,
        &mut pose,
        HumanBone::Head,
        Quat::from_euler(glam::EulerRot::YXZ, 0.5 * amount, 0.25 * amount, 0.0),
    );
    for (side, sign) in [(Side::Left, 1.0), (Side::Right, -1.0)] {
        let (upper, lower, hand) = match side {
            Side::Left => (
                HumanBone::LeftUpperArm,
                HumanBone::LeftLowerArm,
                HumanBone::LeftHand,
            ),
            Side::Right => (
                HumanBone::RightUpperArm,
                HumanBone::RightLowerArm,
                HumanBone::RightHand,
            ),
        };
        turn(
            solver,
            &mut pose,
            upper,
            Quat::from_rotation_x(-0.9 * amount) * Quat::from_rotation_z(0.3 * sign * amount),
        );
        turn(
            solver,
            &mut pose,
            lower,
            Quat::from_rotation_y(0.8 * sign * amount),
        );
        turn(
            solver,
            &mut pose,
            hand,
            Quat::from_rotation_z(0.6 * sign * amount),
        );
        for (index, digit) in Digit::ALL.into_iter().enumerate() {
            for segment in Segment::ALL {
                let Some(bone) = solver.bone(HumanBone::Finger(side, digit, segment)) else {
                    continue;
                };
                // Each joint curls about its own hinge (the bone's X axis),
                // as a real finger does; the thumb's base also swings.
                let world = solver.rig.world(&pose);
                let hinge = -world[bone].x_axis.truncate().normalize();
                let axis = if digit == Digit::Thumb && segment == Segment::Proximal {
                    (hinge + Vec3::Y).normalize()
                } else {
                    hinge
                };
                let curl = (0.3 + 0.12 * index as f32) * amount;
                turn(
                    solver,
                    &mut pose,
                    HumanBone::Finger(side, digit, segment),
                    Quat::from_axis_angle(axis, curl),
                );
            }
        }
    }
    pose
}

pub(crate) fn degrees(a: Quat, b: Quat) -> f32 {
    a.angle_between(b).to_degrees()
}

fn direction_degrees(a: Vec3, b: Vec3) -> f32 {
    a.normalize().angle_between(b.normalize()).to_degrees()
}

#[test]
fn raw_rows_read_back_as_packed() {
    let solver = solver();
    let mut frame = synth::frame(&solver, &busy_pose(&solver, 1.0), 0.25);
    frame.hands[1] = None;
    frame.controllers[1] = Some(Controller {
        grip: Pose::new(Vec3::new(0.1, 1.2, -0.3), Quat::from_rotation_y(0.4)),
        aim: Pose::new(Vec3::new(0.1, 1.25, -0.35), Quat::from_rotation_x(-0.2)),
        trigger: 0.75,
        squeeze: 1.0,
        buttons: frame::buttons::PRIMARY | frame::buttons::MENU,
    });
    let values = pack_all(std::slice::from_ref(&frame));
    assert_eq!(values.len(), RAW_STRIDE);
    let read = unpack_all(RAW_LAYOUT, &values).unwrap();
    assert_eq!(read.len(), 1);
    let read = &read[0];
    assert_eq!(read.time, 0.25);
    assert!(read.hands[1].is_none() && read.controllers[0].is_none());
    assert_eq!(read.controllers[1], frame.controllers[1]);
    let (a, b) = (read.hands[0].unwrap(), frame.hands[0].unwrap());
    for (a, b) in a.joints.iter().zip(&b.joints) {
        assert!(a.position.distance(b.position) < 1e-6);
        assert!(degrees(a.orientation, b.orientation) < 0.01);
    }
    assert!(unpack_all("another-layout", &values).is_none());
    // Which joints were seen survives the row.
    let mut guessed = frame.clone();
    guessed.hands[0].as_mut().unwrap().tracked = 0b10_1010_1010_1010_1010_1010_1010;
    let read = unpack_all(RAW_LAYOUT, &pack_all(&[guessed.clone()])).unwrap();
    assert_eq!(
        read[0].hands[0].unwrap().tracked,
        guessed.hands[0].unwrap().tracked
    );
    // A first-layout row (no seen joints) reads as every joint seen.
    let old = &values[..frame::RAW_STRIDE_1];
    let read = unpack_all(frame::RAW_LAYOUT_1, old).unwrap();
    assert_eq!(read[0].hands[0].unwrap().tracked, ALL_JOINTS);
}

#[test]
fn the_rest_pose_solves_back_to_rest() {
    let solver = solver();
    let rest = solver.rest_pose();
    let frame = synth::frame(&solver, &rest, 0.0);
    assert!(frame.head.is_some() && frame.hands.iter().all(Option::is_some));
    let mut pose = rest.clone();
    solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
    let (want, got) = (solver.rig.world(&rest), solver.rig.world(&pose));
    for bone in solver.solved_bones() {
        let name = &solver.rig.bones[bone].name;
        assert!(
            position(&want, bone).distance(position(&got, bone)) < 0.002,
            "{name} moved"
        );
        assert!(
            degrees(rotation(&want[bone]), rotation(&got[bone])) < 1.0,
            "{name} turned"
        );
    }
}

#[test]
fn a_busy_pose_solves_back_with_its_head_wrists_hands_and_fingers() {
    let solver = solver();
    let posed = busy_pose(&solver, 1.0);
    let frame = synth::frame(&solver, &posed, 0.0);
    let mut pose = solver.rest_pose();
    solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
    let (want, got) = (solver.rig.world(&posed), solver.rig.world(&pose));
    let rest = solver.rig.world(&solver.rest_pose());
    let mut compared = 0;
    let head = solver.bone(HumanBone::Head).unwrap();
    assert!(degrees(rotation(&want[head]), rotation(&rest[head])) > 20.0);
    assert!(degrees(rotation(&want[head]), rotation(&got[head])) < 1.0);
    assert!(position(&want, head).distance(position(&got, head)) < 0.01);
    for side in [Side::Left, Side::Right] {
        let hand = solver
            .bone(if side == Side::Left {
                HumanBone::LeftHand
            } else {
                HumanBone::RightHand
            })
            .unwrap();
        // The arm may bend its elbow another way; the wrist and hand land.
        assert!(
            position(&want, hand).distance(position(&got, hand)) < 0.01,
            "{side:?} wrist"
        );
        assert!(
            degrees(rotation(&want[hand]), rotation(&got[hand])) < 2.0,
            "{side:?} hand"
        );
        for digit in Digit::ALL {
            let chain = &solver.fingers[if side == Side::Left { 0 } else { 1 }][digit as usize];
            for segment in 0..3 {
                let (Some(a), Some(b)) = (
                    crate::solve::segment_direction(&want, chain, segment),
                    crate::solve::segment_direction(&got, chain, segment),
                ) else {
                    continue;
                };
                let at_rest = crate::solve::segment_direction(&rest, chain, segment).unwrap();
                assert!(
                    direction_degrees(a, at_rest) > 10.0,
                    "{side:?} {digit:?} {segment} didn't move"
                );
                assert!(
                    direction_degrees(a, b) < 2.0,
                    "{side:?} {digit:?} segment {segment}"
                );
                compared += 1;
            }
        }
    }
    // Every finger segment of both hands was checked.
    assert_eq!(compared, 30);
}

#[test]
fn a_recorded_replay_becomes_a_take_file_that_plays_as_solved() {
    let solver = solver();
    // One second of a wave: the busy pose growing and shrinking, at 72 Hz.
    let frames: Vec<TrackedFrame> = (0..=72)
        .map(|i| {
            let time = i as f64 / 72.0;
            let amount = (time as f32 * std::f32::consts::PI).sin();
            synth::frame(&solver, &busy_pose(&solver, amount), 10.0 + time)
        })
        .collect();
    let mut headset = Replay::new(frames);
    assert_eq!(headset.info().runtime, "Replay");
    assert!(headset.info().tracks.fingers);
    let mut recorder = Recorder::new();
    // Frames before Record aren't kept, but still preview.
    headset.advance(9.0);
    assert!(recorder.poll(&mut headset).is_none());
    recorder.start();
    headset.advance(1.5);
    recorder.poll(&mut headset);
    headset.advance(1.0);
    let newest = recorder.poll(&mut headset).unwrap();
    assert_eq!(newest.time, 11.0);
    assert!((recorder.seconds() - 1.0).abs() < 1e-9);
    let frames = recorder.stop();
    assert_eq!(frames.len(), 73);
    assert_eq!(frames[0].time, 0.0);
    assert!(!recorder.is_recording() && recorder.seconds() == 0.0);

    let take = solver.take("Wave", &frames, &Calibration::IDENTITY, 30.0);
    assert_eq!(take.frames(), 30);
    let file = take_file(
        take.clone(),
        &frames,
        XrRecorded {
            runtime: "Replay".into(),
            system: String::new(),
            target: "assets/models/Humanoid/Humanoid.glb".into(),
        },
        &SolveSettings {
            calibration: Calibration::IDENTITY,
            mirrored: false,
            locks: Vec::new(),
            limb_locks: Vec::new(),
            gaps: Vec::new(),
            parts: Parts::default(),
        },
    );
    let bytes = file.to_bytes();
    let read = XrTakeFile::from_bytes(&bytes).unwrap();
    assert_eq!(
        file_settings(&read),
        Some(SolveSettings {
            calibration: Calibration::IDENTITY,
            mirrored: false,
            locks: Vec::new(),
            limb_locks: Vec::new(),
            gaps: Vec::new(),
            parts: Parts::default(),
        })
    );
    assert_eq!(Replay::from_file(&read).unwrap().frames().len(), 73);

    // The take as assets read it poses the rig as the solver did.
    let played = &load_xr_takes(&bytes).unwrap()[0];
    let binding = played.bind(&solver.rig);
    let mut from_file = solver.rest_pose();
    played.sample(0.5, &binding, &solver.rig, &mut from_file);
    let mut solved = solver.rest_pose();
    take.sample(0.5, &take.bind(&solver.rig), &solver.rig, &mut solved);
    for (a, b) in from_file.iter().zip(&solved) {
        // f32 acos near 1 reads identical turns as up to ~0.06° apart.
        assert!(degrees(a.rotation, b.rotation) < 0.1);
        assert!(a.translation.distance(b.translation) < 1e-5);
    }
    // Half way through, the wave is at its widest: the right hand is far
    // from where it rests.
    let hand = solver.bone(HumanBone::RightHand).unwrap();
    let rest = solver.rig.world(&solver.rest_pose());
    assert!(position(&solver.rig.world(&from_file), hand).distance(position(&rest, hand)) > 0.2);
}

#[test]
fn a_looping_replay_goes_round_without_losing_time() {
    let frames: Vec<TrackedFrame> = (0..=4)
        .map(|i| TrackedFrame {
            time: f64::from(i) * 0.25,
            ..TrackedFrame::default()
        })
        .collect();
    let mut replay = Replay::new(frames);
    replay.looping = true;
    replay.advance(0.6);
    assert_eq!(replay.poll().len(), 3);
    replay.advance(0.65);
    // 0.75 and 1.0, then round again to 0.25 (1.25 - 1.0).
    let times: Vec<f64> = replay.poll().iter().map(|frame| frame.time).collect();
    assert_eq!(times, vec![0.75, 1.0, 0.25]);
}

#[test]
fn standing_calibration_lines_the_wearer_up_with_the_character() {
    let solver = solver();
    // A wearer 1.6 m tall at their eyes, standing at (1, 0, 2), looking +X.
    let looking_x = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    assert!((looking_x * Vec3::NEG_Z).distance(Vec3::X) < 1e-5);
    let frame = TrackedFrame {
        head: Some(Pose::new(Vec3::new(1.0, 1.6, 2.0), looking_x)),
        ..TrackedFrame::default()
    };
    let calibration = Calibration::standing(&frame, &solver).unwrap();
    // Their eyes are the character's at rest, and their forward its.
    assert!(
        calibration
            .point(Vec3::new(1.0, 1.6, 2.0))
            .distance(solver.eye)
            < 1e-4
    );
    assert!(calibration.direction(Vec3::X).distance(solver.forward) < 1e-4);
    // A step forward is a step forward, scaled to the character.
    let step = calibration.point(Vec3::new(1.5, 1.6, 2.0)) - solver.eye;
    assert!(step.normalize().distance(solver.forward) < 1e-4);
    assert!((step.length() - 0.5 * calibration.scale).abs() < 1e-4);
    // No head, no calibration.
    assert!(Calibration::standing(&TrackedFrame::default(), &solver).is_none());
}

#[test]
fn bending_down_leans_the_spine_before_the_hips_drop() {
    let solver = solver();
    let rest = solver.rest_pose();
    let mut frame = synth::frame(&solver, &rest, 0.0);
    let head = frame.head.as_mut().unwrap();
    head.position.y -= 0.15;
    let mut pose = rest.clone();
    solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
    let hips = solver.bone(HumanBone::Hips).unwrap();
    let (before, after) = (solver.rig.world(&rest), solver.rig.world(&pose));
    // A small dip is a lean: the hips stay up and go back.
    assert!((position(&after, hips).y - position(&before, hips).y).abs() < 0.01);
    let back = (position(&before, hips) - position(&after, hips)).dot(solver.forward);
    assert!(back > 0.05, "the hips go back {back}");
}

#[test]
fn a_rig_without_arms_is_refused_by_name() {
    let mut rig = human();
    for bone in &mut rig.bones {
        if bone.name.contains("Arm") || bone.name.ends_with("Hand") {
            bone.name = format!("Unnamed{}", bone.name.len());
        }
    }
    let map = HumanoidMap::detect(&rig.bones);
    let error = Solver::new(rig, map).unwrap_err();
    assert!(error.missing.contains(&"LeftUpperArm"), "{error}");
    assert!(error.to_string().contains("rig definition"));
}

/// The rest pose with the left arm swung out and the elbow bent.
fn left_arm_up(solver: &Solver) -> Vec<BoneTransform> {
    let mut pose = solver.rest_pose();
    turn(
        solver,
        &mut pose,
        HumanBone::LeftUpperArm,
        Quat::from_axis_angle(solver.forward, -1.1) * Quat::from_rotation_y(0.4),
    );
    turn(
        solver,
        &mut pose,
        HumanBone::LeftLowerArm,
        Quat::from_axis_angle(Vec3::Y, 0.8),
    );
    pose
}

#[test]
fn mirroring_swaps_the_hands_and_twice_gives_the_recording_back() {
    let solver = solver();
    let frame = synth::frame(&solver, &busy_pose(&solver, 1.0), 0.0);
    let mirror = Mirror::facing(&frame).unwrap();
    let once = mirror.frame(&frame);
    // The left hand's wrist is now the right's, reflected.
    let left = frame.hands[0].unwrap();
    let right = once.hands[1].unwrap();
    assert!(
        right
            .position(HandJoint::Wrist)
            .distance(mirror.point(left.position(HandJoint::Wrist)))
            < 1e-5
    );
    // Still a head looking the mirrored way, upright.
    let head = once.head.unwrap();
    let ahead = frame.head.unwrap().orientation * Vec3::NEG_Z;
    let mirrored_ahead = mirror.point(ahead + mirror.origin) - mirror.origin;
    assert!((head.orientation * Vec3::NEG_Z).distance(mirrored_ahead) < 1e-4);
    // Twice is the recording.
    let twice = mirror.frame(&once);
    let poses = |f: &TrackedFrame| {
        let mut all = vec![f.head.unwrap()];
        for hand in f.hands.iter().flatten() {
            all.extend(hand.joints);
        }
        all
    };
    for (a, b) in poses(&frame).iter().zip(&poses(&twice)) {
        assert!(a.position.distance(b.position) < 1e-5);
        assert!(degrees(a.orientation, b.orientation) < 0.1);
    }
}

#[test]
fn a_left_handed_recording_solves_as_a_right_handed_take() {
    let solver = solver();
    let frames: Vec<TrackedFrame> = (0..2)
        .map(|i| synth::frame(&solver, &left_arm_up(&solver), f64::from(i) * 0.1))
        .collect();
    let posed = |mirrored: bool| {
        let (take, settings) = solve(
            &solver,
            "Arm",
            &frames,
            &SolveOptions {
                mirrored,
                ..SolveOptions::default()
            },
            30.0,
        )
        .unwrap();
        assert_eq!(settings.mirrored, mirrored);
        let mut pose = solver.rest_pose();
        take.sample(0.0, &take.bind(&solver.rig), &solver.rig, &mut pose);
        solver.rig.world(&pose)
    };
    let as_recorded = posed(false);
    let as_mirrored = posed(true);
    let rest = solver.rig.world(&solver.rest_pose());
    let left = solver.bone(HumanBone::LeftHand).unwrap();
    let right = solver.bone(HumanBone::RightHand).unwrap();
    // Recorded: the left hand is up, the right at rest.
    assert!(position(&as_recorded, left).distance(position(&rest, left)) > 0.2);
    assert!(position(&as_recorded, right).distance(position(&rest, right)) < 0.03);
    // Mirrored: the right hand is where the left was, reflected across the
    // character's middle, and the left hand rests.
    let middle = Mirror {
        origin: Vec3::new(solver.eye.x, 0.0, solver.eye.z),
        normal: solver.forward.cross(Vec3::Y).normalize(),
    };
    let reflected = middle.point(position(&as_recorded, left));
    assert!(
        position(&as_mirrored, right).distance(reflected) < 0.03,
        "right hand {} away from the reflected left",
        position(&as_mirrored, right).distance(reflected)
    );
    assert!(position(&as_mirrored, left).distance(position(&rest, left)) < 0.03);
}

#[test]
fn a_take_is_sized_by_standing_height_even_when_it_starts_sitting() {
    let solver = solver();
    let ahead = Quat::IDENTITY;
    // Sitting (1.2 m) for 80 frames, then standing (1.7 m) for 20.
    let frames: Vec<TrackedFrame> = (0..100)
        .map(|i| TrackedFrame {
            time: f64::from(i) / 60.0,
            head: Some(Pose::new(
                Vec3::new(0.0, if i < 80 { 1.2 } else { 1.7 }, 0.0),
                ahead,
            )),
            ..TrackedFrame::default()
        })
        .collect();
    assert_eq!(standing_eye_height(&frames), Some(1.7));
    let (_, settings) = solve(&solver, "Sit", &frames, &SolveOptions::default(), 30.0).unwrap();
    let expected = (solver.eye.y - solver.floor) / 1.7;
    assert!((settings.calibration.scale - expected).abs() < 1e-5);
    // A height given wins.
    let (_, given) = solve(
        &solver,
        "Sit",
        &frames,
        &SolveOptions {
            eye_height: Some(1.5),
            ..SolveOptions::default()
        },
        30.0,
    )
    .unwrap();
    assert!((given.calibration.scale - (solver.eye.y - solver.floor) / 1.5).abs() < 1e-5);
    assert!(standing_eye_height(&[]).is_none());
}

#[test]
fn viewpoints_follow_the_head_and_hands() {
    let solver = solver();
    let rest = solver.viewpoints(&solver.rest_pose());
    // At rest the eyes are at the solver's eye, looking the way it faces,
    // and the palms sit beside the hips, the left on the character's left.
    assert!(rest.eye.distance(solver.eye) < 1e-4);
    assert!(rest.looking.dot(solver.forward) > 0.999);
    assert!(rest.facing.dot(solver.forward) > 0.999);
    let left = Vec3::Y.cross(solver.forward);
    assert!((rest.palms[0] - rest.palms[1]).dot(left) > 0.2);
    assert!(rest.eye_height > 1.0 && rest.eye_height < 2.0);
    // Turning the head turns the eyes and where they look with it.
    let mut pose = solver.rest_pose();
    turn(
        &solver,
        &mut pose,
        HumanBone::Head,
        Quat::from_rotation_y(0.6),
    );
    let turned = solver.viewpoints(&pose);
    let angle = turned.looking.angle_between(rest.looking);
    assert!((angle - 0.6).abs() < 0.02, "{angle}");
    assert!(turned.eye.distance(rest.eye) > 0.01);
    assert_eq!(turned.palms, rest.palms);
}

#[test]
fn a_palm_turned_out_turns_the_forearm_not_just_the_wrist() {
    let solver = solver();
    let mut wringing = solver.clone();
    wringing.set_turn_forearms(false);
    // The left arm bent in front, then the hand turned 110 degrees about
    // the forearm: a palm turned up and out.
    let mut pose = busy_pose(&solver, 0.6);
    let world = solver.rig.world(&pose);
    let lower = solver.bone(HumanBone::LeftLowerArm).unwrap();
    let hand = solver.bone(HumanBone::LeftHand).unwrap();
    let along = (position(&world, hand) - position(&world, lower)).normalize();
    turn(
        &solver,
        &mut pose,
        HumanBone::LeftHand,
        Quat::from_axis_angle(along, 110_f32.to_radians()),
    );
    let frame = synth::frame(&solver, &pose, 0.0);
    let hand_world = rotation(&solver.rig.world(&pose)[hand]);
    let solved = |solver: &Solver| {
        let mut out = solver.rest_pose();
        solver.solve(&frame, &Calibration::IDENTITY, &mut out);
        out
    };
    let (turned, wrung) = (solved(&solver), solved(&wringing));
    let twist = |pose: &[BoneTransform]| {
        solver
            .wrist_twist(pose, HandSide::Left, hand_world)
            .abs()
            .to_degrees()
    };
    let (now, before) = (twist(&turned), twist(&wrung));
    eprintln!("wrist twist {before:.0} -> {now:.0} degrees");
    assert!(before > 60.0, "{before}");
    assert!(now < before - 30.0, "{before} -> {now}");
    // The hand itself ends up the same: where and how it's turned.
    let [a, b] = [&turned, &wrung].map(|pose| solver.rig.world(pose)[hand]);
    assert!(position(&[a], 0).distance(position(&[b], 0)) < 0.01);
    assert!(degrees(rotation(&a), rotation(&b)) < 2.0);
}

/// `frame` with everything in it `by` higher.
fn raised(frame: &TrackedFrame, by: Vec3) -> TrackedFrame {
    let lift = |pose: &mut Pose| pose.position += by;
    let mut frame = frame.clone();
    frame.head.iter_mut().for_each(lift);
    for hand in frame.hands.iter_mut().flatten() {
        hand.joints.iter_mut().for_each(lift);
    }
    frame.body = None;
    frame
}

#[test]
fn a_wearer_whose_eyes_sit_low_is_sized_by_their_hands() {
    let solver = solver();
    let standing = synth::frame(&solver, &solver.rest_pose(), 0.0);
    let wrist = |frame: &TrackedFrame| frame.hands[0].unwrap().position(HandJoint::Wrist);
    // Seated, or on a runtime whose floor is 30 cm high: the eyes read
    // 30 cm low while the hands are the character's size.
    let low = raised(&standing, Vec3::new(0.0, -0.3, 0.0));
    let eyes = low.head.unwrap().position.y;
    let mut calibration = Calibration::standing_at(&low, &solver, eyes).unwrap();
    assert!(calibration.scale > 1.15, "{}", calibration.scale);
    let hands = hand_scale(&solver, std::slice::from_ref(&low)).unwrap();
    calibration.size_by_hands(&solver, hands);
    assert!(
        (calibration.scale - 1.0).abs() < 0.02,
        "{}",
        calibration.scale
    );
    assert_eq!(calibration.hand_scale, hands);
    // The eyes still land on the character's, and the wrists where the
    // character's rest: within reach.
    assert!(
        calibration
            .point(low.head.unwrap().position)
            .distance(solver.eye)
            < 0.01
    );
    let at_rest = Calibration::standing_at(&standing, &solver, eyes + 0.3).unwrap();
    let rest_wrist = at_rest.point(wrist(&standing));
    assert!(calibration.point(wrist(&low)).distance(rest_wrist) < 0.02);

    // A wearer whose eyes and hands agree keeps the eye height's size.
    let eyes = standing.head.unwrap().position.y;
    let mut agreeing = Calibration::standing_at(&standing, &solver, eyes).unwrap();
    let scale = agreeing.scale;
    agreeing.size_by_hands(&solver, 1.05);
    assert_eq!(agreeing.scale, scale);
    assert_eq!(agreeing.hand_scale, 1.05);

    // Solving a take does the same, unless the eye height is typed in.
    let frames: Vec<TrackedFrame> = (0..30)
        .map(|i| TrackedFrame {
            time: f64::from(i) / 30.0,
            ..low.clone()
        })
        .collect();
    let (_, settings) = solve(&solver, "Low", &frames, &SolveOptions::default(), 30.0).unwrap();
    assert!((settings.calibration.scale - 1.0).abs() < 0.02);
    let typed = SolveOptions {
        eye_height: Some(eyes - 0.3),
        ..SolveOptions::default()
    };
    let (_, settings) = solve(&solver, "Low", &frames, &typed, 30.0).unwrap();
    assert!(settings.calibration.scale > 1.15);
}
