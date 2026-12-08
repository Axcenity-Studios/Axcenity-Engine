//! Grip locks and filling in lost hands.

use glam::{Quat, Vec3};

use crate::hands::{blend, finger_joints, fingers};
use crate::tests::{busy_pose, solver};
use crate::*;

fn moving_hands(count: usize) -> Vec<TrackedFrame> {
    let solver = solver();
    (0..count)
        .map(|i| {
            let mut frame = synth::frame(&solver, &busy_pose(&solver, 1.0), i as f64 / 60.0);
            // The left hand drifts 1 cm a frame along +X.
            let hand = frame.hands[0].as_mut().unwrap();
            for joint in &mut hand.joints {
                joint.position.x += i as f32 * 0.01;
            }
            frame
        })
        .collect()
}

fn wrist_x(frame: &TrackedFrame) -> f32 {
    frame.hands[0].unwrap().position(HandJoint::Wrist).x
}

#[test]
fn a_hand_is_trusted_only_with_its_wrist_and_most_joints_seen() {
    let hand = moving_hands(1)[0].hands[0].unwrap();
    assert!(hand.trusted(ALL_JOINTS));
    let no_wrist = Hand {
        tracked: ALL_JOINTS & !(1 << HandJoint::Wrist as u32),
        ..hand
    };
    assert!(!no_wrist.trusted(ALL_JOINTS));
    // Index and middle guessed: 10 of 25 joints, too many.
    let hidden = finger_joints(fingers::INDEX | fingers::MIDDLE);
    let fingers_hidden = Hand {
        tracked: ALL_JOINTS & !hidden,
        ..hand
    };
    assert!(!fingers_hidden.trusted(ALL_JOINTS));
    // Locking those fingers makes the hand trusted again.
    let shape = HandShape::of(&hand);
    let locked = shape.lock(&fingers_hidden, fingers::INDEX | fingers::MIDDLE);
    assert!(locked.trusted(ALL_JOINTS));
}

#[test]
fn a_lost_stretch_is_blended_between_the_good_frames_and_listed() {
    let mut frames = moving_hands(30);
    let truth: Vec<f32> = frames.iter().map(wrist_x).collect();
    // Frames 10..=19: the runtime guesses (stays where it lost the hand).
    let lost = frames[9].hands[0].unwrap();
    for frame in &mut frames[10..20] {
        frame.hands[0] = Some(Hand { tracked: 0, ..lost });
    }
    // Frames 0..=2: no left hand yet.
    for frame in &mut frames[..3] {
        frame.hands[0] = None;
    }
    let (filled, gaps) = prepare(&frames, &[], &[]);
    assert_eq!(
        gaps,
        vec![
            Gap {
                side: HandSide::Left,
                from: 0.0,
                to: 2.0 / 60.0
            },
            Gap {
                side: HandSide::Left,
                from: 10.0 / 60.0,
                to: 19.0 / 60.0
            },
        ]
    );
    // Moving steadily, the blend lands on the true path.
    for i in 10..20 {
        assert!((wrist_x(&filled[i]) - truth[i]).abs() < 1e-4, "frame {i}");
        assert_eq!(filled[i].hands[0].unwrap().tracked, 0);
    }
    // Before the hand is seen, it holds where it's first seen.
    assert!((wrist_x(&filled[0]) - truth[3]).abs() < 1e-5);
    // The right hand, seen throughout, is untouched.
    assert_eq!(filled[15].hands[1], frames[15].hands[1]);
}

#[test]
fn a_blended_hand_keeps_its_size_while_it_turns() {
    let hand = moving_hands(1)[0].hands[0].unwrap();
    let turn = Pose::new(Vec3::new(0.0, 0.3, 0.0), Quat::from_rotation_y(1.5));
    let turned = Hand {
        joints: hand.joints.map(|joint| turn.then(&joint)),
        ..hand
    };
    let half = blend(&hand, &turned, 0.5);
    let span = |hand: &Hand| {
        hand.position(HandJoint::Wrist)
            .distance(hand.position(HandJoint::MiddleTip))
    };
    assert!((span(&half) - span(&hand)).abs() < 1e-4);
}

#[test]
fn a_grip_lock_holds_its_fingers_while_the_wrist_and_other_fingers_move() {
    let frames = moving_hands(20);
    let grip = HandShape::of(&frames[0].hands[0].unwrap());
    // The recorded fingers open up a little each frame after 5.
    let mut moving = frames.clone();
    for (i, frame) in moving.iter_mut().enumerate().skip(5) {
        let hand = frame.hands[0].as_mut().unwrap();
        let wrist = hand.position(HandJoint::Wrist);
        for joint in &mut hand.joints[2..] {
            joint.position = wrist + (joint.position - wrist) * (1.0 + i as f32 * 0.02);
        }
    }
    let lock = GripLock {
        side: HandSide::Left,
        fingers: fingers::INDEX,
        from: 5.0 / 60.0,
        to: 15.0 / 60.0,
        shape: grip,
    };
    let mut locked = moving.clone();
    apply_locks(&mut locked, &[lock]);
    let index = HandJoint::IndexTip as usize;
    let middle = HandJoint::MiddleTip as usize;
    for i in 5..=15 {
        let hand = locked[i].hands[0].unwrap();
        let wrist = hand.joint(HandJoint::Wrist);
        // The index finger holds its captured shape on the live wrist...
        let held = wrist.then(&grip.joints[index]).position;
        assert!(
            hand.joints[index].position.distance(held) < 1e-5,
            "frame {i}"
        );
        // ...which still moves...
        assert_eq!(*wrist, *moving[i].hands[0].unwrap().joint(HandJoint::Wrist));
        // ...and the middle finger stays live.
        assert_eq!(
            hand.joints[middle],
            moving[i].hands[0].unwrap().joints[middle]
        );
    }
    // Outside the lock, nothing changes.
    assert_eq!(locked[16].hands[0], moving[16].hands[0]);
    assert_eq!(locked[4].hands[0], moving[4].hands[0]);
}

#[test]
fn locks_and_gaps_are_kept_with_the_take_and_solve_again() {
    let solver = solver();
    let mut frames = moving_hands(30);
    for frame in &mut frames[12..18] {
        frame.hands[1] = None;
    }
    let grip = HandShape::of(&frames[0].hands[0].unwrap());
    let options = SolveOptions {
        locks: vec![GripLock {
            side: HandSide::Left,
            fingers: fingers::ALL,
            from: 0.1,
            to: 0.3,
            shape: grip,
        }],
        ..SolveOptions::default()
    };
    let (take, settings) = solve(&solver, "Grip", &frames, &options, 30.0).unwrap();
    assert_eq!(settings.locks, options.locks);
    assert_eq!(settings.gaps.len(), 1);
    assert_eq!(settings.gaps[0].side, HandSide::Right);
    let file = take_file(
        take,
        &frames,
        axcenity_assets::XrRecorded::default(),
        &settings,
    );
    let read = axcenity_assets::XrTakeFile::from_bytes(&file.to_bytes()).unwrap();
    assert_eq!(file_settings(&read), Some(settings));
}

#[test]
fn a_take_keys_only_the_layers_asked_for() {
    let solver = solver();
    let frames = moving_hands(10);
    let fingers = solver.finger_bone_names();
    assert_eq!(
        fingers.len(),
        30,
        "the human has 3 bones on each of 10 fingers"
    );
    let tracks = |parts: Parts| {
        let options = SolveOptions {
            parts,
            ..SolveOptions::default()
        };
        let (take, settings) = solve(&solver, "Layer", &frames, &options, 30.0).unwrap();
        assert_eq!(settings.parts, parts);
        take.tracks
            .iter()
            .map(|track| track.bone.clone())
            .collect::<Vec<_>>()
    };
    let all = tracks(Parts::default());
    let base = tracks(Parts {
        fingers: false,
        ..Parts::default()
    });
    let only_fingers = tracks(Parts {
        body: false,
        ..Parts::default()
    });
    assert_eq!(base.len() + only_fingers.len(), all.len());
    assert!(
        only_fingers
            .iter()
            .all(|bone| fingers.contains(&bone.as_str()))
    );
    assert!(base.iter().all(|bone| !fingers.contains(&bone.as_str())));
    assert_eq!(only_fingers.len(), 30);
}
