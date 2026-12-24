//! Grip locks and filling in lost hands.

use axcenity_assets::BoneTransform;
use glam::{Mat3, Quat, Vec3};

use crate::hands::{blend, finger_joints, fingers};
use crate::solve::rotation;
use crate::tests::{busy_pose, solver, turn};
use crate::*;
use axcenity_anim::{Digit, HumanBone, Segment, Side};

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

/// `hand` moved so its wrist is at `wrist`, and shrunk about it by `size`.
fn placed(hand: &Hand, wrist: Vec3, size: f32) -> Hand {
    let from = hand.position(HandJoint::Wrist);
    Hand {
        joints: hand
            .joints
            .map(|joint| Pose::new(wrist + (joint.position - from) * size, joint.orientation)),
        ..*hand
    }
}

#[test]
fn hands_that_meet_keep_the_wearers_spacing_at_hand_scale() {
    let frame = &moving_hands(1)[0];
    let (left, right) = (frame.hands[0].unwrap(), frame.hands[1].unwrap());
    let calibration = Calibration {
        scale: 1.0,
        hand_scale: 1.25,
        ..Calibration::IDENTITY
    };
    // Wrists 6 cm apart (a clap): the gap grows by the hand scale, about
    // the same middle.
    let near = [
        Some(placed(&left, Vec3::new(-0.03, 1.2, -0.3), 1.0)),
        Some(placed(&right, Vec3::new(0.03, 1.2, -0.3), 1.0)),
    ];
    let [l, r] = crate::solve::wrist_targets(&near, &calibration).map(Option::unwrap);
    assert!(
        (l.distance(r) - 0.06 * 1.25).abs() < 1e-5,
        "{}",
        l.distance(r)
    );
    assert!(((l + r) / 2.0).distance(Vec3::new(0.0, 1.2, -0.3)) < 1e-5);
    // A metre apart: each wrist at body scale, as before.
    let far = [
        Some(placed(&left, Vec3::new(-0.5, 1.2, -0.3), 1.0)),
        Some(placed(&right, Vec3::new(0.5, 1.2, -0.3), 1.0)),
    ];
    let [l, r] = crate::solve::wrist_targets(&far, &calibration).map(Option::unwrap);
    assert!((l.distance(r) - 1.0).abs() < 1e-5);
}

#[test]
fn a_wearer_with_smaller_hands_gets_a_hand_scale_over_one() {
    let solver = solver();
    let frames: Vec<TrackedFrame> = moving_hands(5)
        .into_iter()
        .map(|mut frame| {
            for hand in frame.hands.iter_mut().flatten() {
                *hand = placed(hand, hand.position(HandJoint::Wrist), 0.8);
            }
            frame
        })
        .collect();
    let scale = hand_scale(&solver, &frames).unwrap();
    assert!((scale - 1.25).abs() < 0.02, "{scale}");
    let (_, settings) = solve(&solver, "Small", &frames, &SolveOptions::default(), 30.0).unwrap();
    assert!((settings.calibration.hand_scale - scale).abs() < 1e-5);
}

#[test]
fn a_hand_hidden_by_the_other_hand_keeps_the_runtimes_estimate() {
    let frame = &moving_hands(1)[0];
    let (left, right) = (frame.hands[0].unwrap(), frame.hands[1].unwrap());
    // The right hand's fingers are hidden (only the wrist seen).
    let hidden = Hand {
        tracked: 1 << HandJoint::Wrist as u32,
        ..right
    };
    let together = TrackedFrame {
        hands: [
            Some(placed(&left, Vec3::new(-0.04, 1.2, -0.3), 1.0)),
            Some(placed(&hidden, Vec3::new(0.04, 1.2, -0.3), 1.0)),
        ],
        ..TrackedFrame::default()
    };
    assert!(hands::counts(&together, HandSide::Right));
    // The same hand alone, far from the other, is a guess to blend over.
    let apart = TrackedFrame {
        hands: [
            Some(placed(&left, Vec3::new(-0.5, 1.2, -0.3), 1.0)),
            Some(placed(&hidden, Vec3::new(0.5, 1.2, -0.3), 1.0)),
        ],
        ..TrackedFrame::default()
    };
    assert!(!hands::counts(&apart, HandSide::Right));
    // Without its wrist seen it's lost even beside the other hand.
    let mut lost = together.clone();
    lost.hands[1].as_mut().unwrap().tracked = 0;
    assert!(!hands::counts(&lost, HandSide::Right));
}

/// A frame of hands meeting: the busy pose's hands moved in until their
/// wrists are 12 cm apart, and each wearer's wrist joint 2 cm further back
/// from the knuckles than the rig's (a palm of another shape).
fn hands_meeting(solver: &Solver) -> TrackedFrame {
    let mut frame = synth::frame(solver, &busy_pose(solver, 1.0), 0.0);
    let [l, r] = [0, 1].map(|s| frame.hands[s].unwrap().position(HandJoint::Wrist));
    let middle = (l + r) / 2.0;
    for (s, wrist) in [(0, l), (1, r)] {
        let hand = frame.hands[s].as_mut().unwrap();
        let goal = middle + (wrist - middle).normalize() * 0.06;
        for joint in &mut hand.joints {
            joint.position += goal - wrist;
        }
        let back = (hand.position(HandJoint::Wrist) - hand.position(HandJoint::MiddleProximal))
            .normalize();
        hand.joints[HandJoint::Wrist as usize].position += back * 0.02;
    }
    frame
}

/// How far the solved hand's joints are from the tracked ones, mean over
/// both hands' finger joints, metres.
fn finger_error(solver: &Solver, frame: &TrackedFrame) -> f32 {
    let mut pose = solver.rest_pose();
    solver.solve(frame, &Calibration::IDENTITY, &mut pose);
    let world = solver.rig().world(&pose);
    let mut sum = 0.0;
    let mut count = 0;
    for side in HandSide::BOTH {
        let hand = frame.hands[side.index()].unwrap();
        for (joint, bone) in solver.hand_joint_bones(side) {
            if joint != HandJoint::Wrist {
                sum += world[bone].w_axis.truncate().distance(hand.position(joint));
                count += 1;
            }
        }
    }
    sum / count as f32
}

#[test]
fn hands_that_meet_are_placed_by_their_fingers_not_only_the_wrist() {
    let fitted = solver();
    let mut wrist_only = fitted.clone();
    wrist_only.set_hand_fit(false);
    let frame = hands_meeting(&fitted);
    let before = finger_error(&wrist_only, &frame);
    let now = finger_error(&fitted, &frame);
    assert!(before > 0.015, "{before}");
    assert!(now < 0.004, "{before} -> {now}");
}

#[test]
fn hands_apart_are_still_placed_by_the_wrist() {
    let fitted = solver();
    let mut wrist_only = fitted.clone();
    wrist_only.set_hand_fit(false);
    let mut frame = synth::frame(&fitted, &busy_pose(&fitted, 1.0), 0.0);
    let [l, r] = frame.hands.map(|h| h.unwrap());
    assert!(crate::solve::hands_apart(&l, &r) > crate::solve::HANDS_APART);
    for hand in frame.hands.iter_mut().flatten() {
        let back = (hand.position(HandJoint::Wrist) - hand.position(HandJoint::MiddleProximal))
            .normalize();
        hand.joints[HandJoint::Wrist as usize].position += back * 0.02;
    }
    let solved = |solver: &Solver| {
        let mut pose = solver.rest_pose();
        solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
        pose
    };
    assert_eq!(solved(&fitted), solved(&wrist_only));
}

#[test]
fn the_figure_shows_the_character_upright_and_mirrored() {
    let solver = solver();
    let lines = solver.figure(&solver.rest_pose());
    assert!(lines.len() > 20, "{}", lines.len());
    for [a, b] in &lines {
        for p in [a, b] {
            assert!(
                (-0.05..1.05).contains(&p.x) && (-0.05..1.05).contains(&p.y),
                "{p}"
            );
        }
    }
    // The head is up top; the left hand (the wearer's) on the left.
    let top = lines.iter().flatten().map(|p| p.y).fold(0.0, f32::max);
    assert!(top > 0.85, "{top}");
    let keep = std::env::var_os("AXCENITY_SNAPSHOTS");
    if let Some(folder) = keep {
        let picture = hud::draw_panel(&hud::PanelView {
            title: "Ready".to_owned(),
            figure: lines,
            ..hud::PanelView::default()
        });
        std::fs::write(
            std::path::Path::new(&folder).join("figure-1024x576.rgba"),
            &picture.pixels,
        )
        .unwrap();
    }
}

/// How far into each other `pose`'s hands sink at worst, as a share of
/// the two capsules' radii (0 just touching or apart, 1 lines crossing):
/// between the hands, and between neighbouring fingers of a hand.
fn sinking(solver: &Solver, pose: &[BoneTransform]) -> (f32, f32) {
    let world = solver.rig().world(pose);
    let [left, right] = HandSide::BOTH.map(|side| solver.hand_capsules(&world, side));
    let depth = |a: &crate::contact::Capsule, b: &crate::contact::Capsule, allowed: f32| {
        let (pa, pb) = crate::contact::closest_points(a.from, a.to, b.from, b.to);
        let radii = (a.radius + b.radius) * allowed;
        ((radii - pa.distance(pb)) / radii).max(0.0)
    };
    let mut between: f32 = 0.0;
    for a in &left {
        for b in &right {
            between = between.max(depth(a, b, 1.0));
        }
    }
    let mut within: f32 = 0.0;
    for hand in [&left, &right] {
        for (i, a) in hand.iter().enumerate() {
            for b in &hand[i + 1..] {
                if let (
                    crate::contact::Part::Finger { finger: fa, .. },
                    crate::contact::Part::Finger { finger: fb, .. },
                ) = (a.part, b.part)
                    && fa.abs_diff(fb) == 1
                {
                    within = within.max(depth(a, b, 0.85));
                }
            }
        }
    }
    (between, within)
}

/// Palms pressed together in front of the chest, fingers forward, the
/// palms' middles `apart` metres apart (less than a palm's thickness
/// sinks them into each other): the right hand is the left mirrored.
fn palms_together(solver: &Solver, apart: f32) -> TrackedFrame {
    let mut frame = synth::frame(solver, &solver.rest_pose(), 0.0);
    let mut left = frame.hands[0].unwrap();
    let wrist = left.position(HandJoint::Wrist);
    let along = (left.position(HandJoint::MiddleProximal) - wrist).normalize();
    let across = (left.position(HandJoint::IndexProximal)
        - left.position(HandJoint::LittleProximal))
    .normalize();
    // Fingers forward (+Z), thumb up: the palm of the left hand then faces
    // the right (-X).
    let from = Mat3::from_cols(along, across, along.cross(across)).transpose();
    let to = Mat3::from_cols(Vec3::Z, Vec3::Y, Vec3::Z.cross(Vec3::Y));
    let turn = Quat::from_mat3(&(to * from)).normalize();
    let goal = Vec3::new(0.0, 1.25, 0.25);
    for joint in &mut left.joints {
        joint.position = goal + turn * (joint.position - wrist);
        joint.orientation = (turn * joint.orientation).normalize();
    }
    // The wrist sits half `apart` to the left (+X) of the body's middle.
    for joint in &mut left.joints {
        joint.position.x += apart / 2.0;
    }
    let mut right = left;
    for joint in &mut right.joints {
        joint.position.x = -joint.position.x;
        let q = joint.orientation;
        joint.orientation = Quat::from_xyzw(q.x, -q.y, -q.z, q.w);
    }
    frame.hands = [Some(left), Some(right)];
    frame
}

#[test]
fn hands_pushed_into_each_other_touch_instead_of_merging() {
    let solver = solver();
    let mut merging = solver.clone();
    merging.set_keep_apart(false);
    // Pressed together harder than palms can be: the tracking's guess
    // when one hand hides the other.
    let frame = palms_together(&solver, -0.01);
    let solved = |solver: &Solver| {
        let mut pose = solver.rest_pose();
        solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
        pose
    };
    let (before, _) = sinking(&solver, &solved(&merging));
    let (between, within) = sinking(&solver, &solved(&solver));
    eprintln!("sinking before {before}, now between {between} within {within}");
    assert!(before > 0.5, "the test hands should merge: {before}");
    assert!(between < 0.15, "{before} -> {between}");
    assert!(within < 0.15, "neighbours: {within}");

    // Fingers laced: one hand half a finger higher, pushed through.
    let mut laced = palms_together(&solver, -0.05);
    for joint in &mut laced.hands[1].as_mut().unwrap().joints {
        joint.position.y += 0.01;
    }
    let mut pose = solver.rest_pose();
    solver.solve(&laced, &Calibration::IDENTITY, &mut pose);
    let (between, within) = sinking(&solver, &pose);
    let mut tracked = merging.rest_pose();
    merging.solve(&laced, &Calibration::IDENTITY, &mut tracked);
    let (opened, past) = opened_and_past(&solver, &tracked, &pose);
    let bent = off_hinge(&solver, &pose);
    eprintln!("laced: between {between} within {within}, opened {opened} past {past} bent {bent}");
    assert!(between < 0.15 && within < 0.15, "{between} {within}");
    // Laced fingers close round the other hand: they don't arch back over
    // it or fan out.
    assert!(
        opened < 3.0 && past < 1.0 && bent < 2.0,
        "{opened} {past} {bent}"
    );
}

#[test]
fn hands_apart_are_left_as_they_are() {
    let solver = solver();
    let mut merging = solver.clone();
    merging.set_keep_apart(false);
    let frame = synth::frame(&solver, &busy_pose(&solver, 1.0), 0.0);
    let solved = |solver: &Solver| {
        let mut pose = solver.rest_pose();
        solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
        pose
    };
    let (kept, apart) = (solved(&solver), solved(&merging));
    for (a, b) in kept.iter().zip(&apart) {
        assert!(a.rotation.angle_between(b.rotation) < 0.01);
    }
}

/// How far each finger joint past the knuckle turns other than about its
/// own hinge (degrees, the worst over both hands): sideways bend and roll.
fn off_hinge(solver: &Solver, pose: &[BoneTransform]) -> f32 {
    let world = solver.rig.world(pose);
    let mut worst = 0.0f32;
    for side in HandSide::BOTH {
        // The thumb swings freely (it has no hinge on the rig).
        for finger in &solver.fingers[side.index()][1..] {
            for segment in 1..3 {
                let (Some(bone), Some(parent)) = (finger.bones[segment], finger.bones[segment - 1])
                else {
                    continue;
                };
                // The joint's own turn, in the parent's frame, from rest.
                let rest = rotation(&solver.rest_world[parent]).inverse()
                    * rotation(&solver.rest_world[bone]);
                let now = rotation(&world[parent]).inverse() * rotation(&world[bone]);
                let turn = now * rest.inverse();
                // The hinge square to the segment, as the solver keeps it.
                let to_parent = rotation(&solver.rest_world[parent]).inverse();
                let along = (to_parent
                    * crate::solve::segment_direction(&solver.rest_world, finger, segment)
                        .unwrap())
                .normalize();
                let hinge = to_parent * solver.rest_world[bone].x_axis.truncate();
                let hinge = (hinge - along * hinge.dot(along)).normalize();
                let along = turn.xyz().dot(hinge) * hinge;
                let swing_twist = Quat::from_xyzw(along.x, along.y, along.z, turn.w).normalize();
                let off = turn * swing_twist.inverse();
                worst = worst.max(off.angle_between(Quat::IDENTITY).to_degrees());
            }
        }
    }
    worst
}

#[test]
fn fingers_bend_only_at_their_joints_and_never_sideways_past_the_knuckle() {
    let solver = solver();
    let truth = busy_pose(&solver, 1.0);
    let mut frame = synth::frame(&solver, &truth, 0.0);
    // Tracking noise: each finger's last two joints knocked 5 mm sideways
    // and the tip bent back past straight.
    for hand in frame.hands.iter_mut().flatten() {
        let across = (hand.position(HandJoint::IndexProximal)
            - hand.position(HandJoint::LittleProximal))
        .normalize();
        for (i, joint) in [
            HandJoint::IndexDistal,
            HandJoint::MiddleTip,
            HandJoint::RingDistal,
            HandJoint::LittleTip,
            HandJoint::ThumbTip,
        ]
        .into_iter()
        .enumerate()
        {
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            hand.joints[joint as usize].position += across * 0.005 * sign;
        }
    }
    let mut pose = solver.rest_pose();
    solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
    let off = off_hinge(&solver, &pose);
    eprintln!("joints past the knuckle turn {off:.2} degrees off their hinge");
    assert!(off < 0.5, "{off}");
    // Unknocked, the fingers still land where they were.
    let clean = synth::frame(&solver, &truth, 0.0);
    let mut pose = solver.rest_pose();
    solver.solve(&clean, &Calibration::IDENTITY, &mut pose);
    assert!(off_hinge(&solver, &pose) < 0.5);
}

#[test]
fn a_finger_bent_back_past_its_reach_stops_at_it() {
    let (dir, hinge) = (Vec3::Z, Vec3::X);
    let limits = crate::solve::limits(axcenity_anim::Digit::Index, 1);
    // 60 degrees backwards (away from the palm, which is hinge × along = -Y).
    let back = Quat::from_axis_angle(hinge, -60f32.to_radians()) * dir;
    let turn = crate::solve::finger_turn(dir, hinge, back, limits).unwrap();
    let got = (turn * dir).angle_between(dir).to_degrees();
    assert!((got - 5.0).abs() < 0.1, "{got}");
    // Within reach it follows exactly.
    let curl = Quat::from_axis_angle(hinge, 80f32.to_radians()) * dir;
    let turn = crate::solve::finger_turn(dir, hinge, curl, limits).unwrap();
    assert!((turn * dir).angle_between(curl) < 1e-3);
}

/// The rest pose with each finger but the thumb curled by `curls` (degrees,
/// knuckle out).
fn curled(solver: &Solver, curls: [f32; 3]) -> Vec<BoneTransform> {
    let mut fist = solver.rest_pose();
    for side in [Side::Left, Side::Right] {
        for digit in [Digit::Index, Digit::Middle, Digit::Ring, Digit::Little] {
            for (segment, curl) in Segment::ALL.into_iter().zip(curls) {
                let role = HumanBone::Finger(side, digit, segment);
                let Some(bone) = solver.bone(role) else {
                    continue;
                };
                let world = solver.rig.world(&fist);
                let hinge = -world[bone].x_axis.truncate().normalize();
                turn(
                    solver,
                    &mut fist,
                    role,
                    Quat::from_axis_angle(hinge, curl.to_radians()),
                );
            }
        }
    }
    fist
}

const FIST: [f32; 3] = [80.0, 95.0, 60.0];

/// Two hands curled by `left` and `right` (degrees a joint) bumped front
/// to front in front of the chest, pressed `into` metres further than the
/// fingers' thickness lets them.
fn fists_together(solver: &Solver, into: f32, left: [f32; 3], right: [f32; 3]) -> TrackedFrame {
    let (curls, right_curls) = (left, right);
    let mut frame = synth::frame(solver, &curled(solver, curls), 0.0);
    let right_frame = synth::frame(solver, &curled(solver, right_curls), 0.0);
    frame.hands[1] = right_frame.hands[0];
    let hands = frame.hands.map(|hand| hand.unwrap());
    let [mut left, mut right] = hands;
    for (hand, sign) in [(&mut left, 1.0), (&mut right, -1.0)] {
        let wrist = hand.position(HandJoint::Wrist);
        let along = (hand.position(HandJoint::MiddleProximal) - wrist).normalize();
        let across = (hand.position(HandJoint::IndexProximal)
            - hand.position(HandJoint::LittleProximal))
        .normalize();
        // Knuckles toward the right hand (-X), index forward.
        let from = Mat3::from_cols(along, across, along.cross(across)).transpose();
        let to = Mat3::from_cols(Vec3::NEG_X, Vec3::Z, Vec3::NEG_X.cross(Vec3::Z));
        let turn = Quat::from_mat3(&(to * from)).normalize();
        let goal = Vec3::new(0.2, 1.25, 0.3);
        for joint in &mut hand.joints {
            joint.position = goal + turn * (joint.position - wrist);
            joint.orientation = (turn * joint.orientation).normalize();
        }
        // The front of the hand (its nearest finger joint) `into` past
        // the middle, less a finger's thickness.
        let thumb = HandJoint::ThumbMetacarpal as usize..=HandJoint::ThumbTip as usize;
        let front = (0..hand.joints.len())
            .filter(|joint| !thumb.contains(joint))
            .map(|joint| hand.joints[joint].position.x)
            .fold(f32::INFINITY, f32::min);
        let thickness = 0.009;
        for joint in &mut hand.joints {
            joint.position.x += thickness - into / 2.0 - front;
        }
        // The right hand is a left one mirrored.
        if sign < 0.0 {
            for joint in &mut hand.joints {
                joint.position.x = -joint.position.x;
                let q = joint.orientation;
                joint.orientation = Quat::from_xyzw(q.x, -q.y, -q.z, q.w);
            }
        }
    }
    frame.hands = [Some(left), Some(right)];
    frame
}

/// The most any finger (not the thumb) of `pose` opens from `tracked`
/// and the most it ends up past its joint's reach either way (degrees).
fn opened_and_past(
    solver: &Solver,
    tracked: &[BoneTransform],
    pose: &[BoneTransform],
) -> (f32, f32) {
    let (tracked, now) = (solver.rig.world(tracked), solver.rig.world(pose));
    let (mut opened, mut past) = (0.0_f32, 0.0_f32);
    for side in HandSide::BOTH {
        for (finger, digit) in Digit::ALL.into_iter().enumerate().skip(1) {
            for segment in 0..3 {
                let curl = |world: &[glam::Mat4]| {
                    solver
                        .finger_curl(world, side, finger, segment)
                        .map(|(_, c)| c.to_degrees())
                };
                if let (Some(was), Some(is)) = (curl(&tracked), curl(&now)) {
                    opened = opened.max(was - is);
                    let (least, most) = crate::solve::limits(digit, segment).curl;
                    past = past.max(least - is).max(is - most);
                }
            }
        }
    }
    (opened, past)
}

#[test]
fn two_fists_pressed_together_stay_fists_and_touch() {
    let solver = solver();
    let mut merging = solver.clone();
    merging.set_keep_apart(false);
    // Two fists, and a fist met by a loose half fist (the tracking's guess
    // at a hand the other hides), its fingers pointing into the fist.
    for (name, right, into) in [
        ("fists", FIST, 0.015),
        ("half fist", [20.0, 35.0, 15.0], 0.04),
    ] {
        let frame = fists_together(&solver, into, FIST, right);
        let solved = |solver: &Solver| {
            let mut pose = solver.rest_pose();
            solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
            pose
        };
        let (tracked, kept) = (solved(&merging), solved(&solver));
        let (before, _) = sinking(&solver, &tracked);
        let (between, _) = sinking(&solver, &kept);
        let (opened, past) = opened_and_past(&solver, &tracked, &kept);
        let bent = off_hinge(&solver, &kept);
        eprintln!(
            "{name}: sinking {before} -> {between}, opened {opened}, past reach {past}, off hinge {bent}"
        );
        assert!(before > 0.3, "{name} should press in: {before}");
        assert!(between < 0.15, "{name}: {before} -> {between}");
        // Every finger stays curled as tracked or closes round the other
        // hand: none opens, bends back or past its reach, or splays.
        assert!(opened < 3.0, "{name}: {opened}");
        assert!(past < 1.0, "{name}: {past}");
        assert!(bent < 2.0, "{name}: {bent}");
    }
}
