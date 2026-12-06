//! MM1: inertial transitions. The pose is continuous where the switch
//! happens (in place and in speed), and is exactly the new state's once the
//! blend is over.

use std::sync::Arc;

use axcenity_assets::{BoneTransform, Keys, Rig, Take, Track};
use axcenity_core::Parameter;
use glam::{Mat4, Quat, Vec3};

use crate::files::{
    BlendMode, Condition, Motion, ParameterDef, StateDef, StateMachineFile, Test, TransitionDef,
};
use crate::{ClipFile, Compiled, LoadedClip, Machine, Parameters};

const MODEL: &str = "assets/models/arm.fbx";

/// One bone, resting at the origin.
fn arm() -> Rig {
    Rig {
        bones: vec![axcenity_assets::Bone {
            name: "Arm".into(),
            parent: None,
            rest: BoneTransform::IDENTITY,
        }],
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    }
}

/// `Slide`: the bone moves +X at 1 m/s and turns about Y, over 2 s.
/// `Still`: the bone stays at -1 m, unturned.
fn takes() -> Arc<Vec<Take>> {
    let track = |from: Vec3, to: Vec3, turn: f32| Track {
        bone: "Arm".into(),
        translation: Keys {
            times: vec![0.0, 2.0],
            values: vec![from, to],
        },
        rotation: Keys {
            times: vec![0.0, 2.0],
            values: vec![Quat::IDENTITY, Quat::from_rotation_y(turn)],
        },
        scale: Keys::default(),
    };
    let take = |name: &str, track: Track| Take {
        skeleton: Default::default(),
        clip: Default::default(),
        name: name.into(),
        duration: 2.0,
        frame_rate: 30.0,
        tracks: vec![track],
    };
    Arc::new(vec![
        take("Slide", track(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), 1.0)),
        take("Still", track(Vec3::NEG_X, Vec3::NEG_X, 0.0)),
    ])
}

fn path(take: &str) -> String {
    format!("assets/animations/arm/{take}.anim.json")
}

fn machine(mode: BlendMode, blend: f64) -> Compiled {
    let takes = takes();
    let file = StateMachineFile {
        parameters: vec![ParameterDef::Bool {
            name: "Go".into(),
            default: false,
        }],
        states: vec![
            StateDef::new("Slide", Motion::Clip(path("Slide")), [0.0, 0.0]),
            StateDef::new("Still", Motion::Clip(path("Still")), [200.0, 0.0]),
        ],
        transitions: vec![
            TransitionDef {
                conditions: vec![Condition {
                    parameter: "Go".into(),
                    test: Test::IsTrue,
                    value: 0.0,
                }],
                blend,
                blend_mode: mode,
                interruptible: true,
                ..TransitionDef::new("Slide", "Still")
            },
            TransitionDef {
                conditions: vec![Condition {
                    parameter: "Go".into(),
                    test: Test::IsFalse,
                    value: 0.0,
                }],
                blend,
                blend_mode: mode,
                interruptible: true,
                ..TransitionDef::new("Still", "Slide")
            },
        ],
        ..StateMachineFile::default()
    };
    let (compiled, problems) = Compiled::new(file, Some(&arm()), |clip| {
        let take = ["Slide", "Still"]
            .into_iter()
            .find(|take| path(take) == clip)
            .ok_or("no such clip")?;
        Ok(LoadedClip::new(
            ClipFile::linked(MODEL, take, 0.0, 2.0),
            Some(takes.clone()),
        ))
    });
    assert_eq!(problems, Vec::<String>::new());
    compiled
}

fn go(on: bool) -> Parameters {
    [("Go".to_owned(), Parameter::Bool(on))].into()
}

const DT: f64 = 1.0 / 60.0;

/// Moves on a frame and takes a transition if one is due, as the Animators
/// do; returns the bone's pose before the transition and after it.
fn frame(
    compiled: &Compiled,
    machine: &mut Machine,
    parameters: &mut Parameters,
) -> (BoneTransform, BoneTransform) {
    let rig = arm();
    machine.advance(compiled, Some(&rig), parameters, DT);
    let before = machine.pose(compiled, &rig, parameters)[0];
    machine.evaluate(compiled, Some(&rig), parameters);
    let after = machine.pose(compiled, &rig, parameters)[0];
    (before, after)
}

/// Slides for half a second, then switches.
fn switched(mode: BlendMode, blend: f64) -> (Compiled, Machine, Parameters, BoneTransform) {
    let compiled = machine(mode, blend);
    let mut machine = Machine::new(&compiled);
    let mut parameters = go(false);
    for _ in 0..30 {
        frame(&compiled, &mut machine, &mut parameters);
    }
    parameters = go(true);
    let (before, after) = frame(&compiled, &mut machine, &mut parameters);
    assert_eq!(compiled.state_name(machine.current.state), "Still");
    assert!(
        (before.translation - after.translation).length() < 1e-4,
        "{before:?} jumped to {after:?}"
    );
    assert!(before.rotation.angle_between(after.rotation) < 1e-3);
    (compiled, machine, parameters, after)
}

#[test]
fn an_inertial_switch_is_continuous_where_it_happens() {
    let (_, machine, _, at) = switched(BlendMode::Inertial, 0.3);
    assert!(machine.fade.is_none(), "it crossfades nothing");
    let inertia = machine.inertia.as_ref().expect("inertializing");
    assert_eq!(inertia.from.state, 0);
    // Half a second in, the slide had the bone half a meter along.
    assert!((at.translation.x - 0.5).abs() < 0.02, "{at:?}");
}

#[test]
fn an_inertial_switch_carries_on_the_old_motion_for_a_moment() {
    // The bone was moving +X; the new state is a metre and a half the
    // other way. A crossfade starts back at once; inertialization keeps
    // going the way it was moving first, then turns round.
    // (A millisecond on: the spring is stiff enough to turn round within a
    // frame.)
    let rig = arm();
    let ms = 1e-3;
    let (compiled, mut machine, parameters, at) = switched(BlendMode::Inertial, 0.3);
    machine.advance(&compiled, Some(&rig), &parameters, ms);
    let next = machine.pose(&compiled, &rig, &parameters)[0];
    let speed = (next.translation.x - at.translation.x) / ms as f32;
    assert!(speed > 0.3, "{speed} m/s");

    let (compiled, mut fading, parameters, at) = switched(BlendMode::Crossfade, 0.3);
    fading.advance(&compiled, Some(&rig), &parameters, ms);
    let next = fading.pose(&compiled, &rig, &parameters)[0];
    let speed = (next.translation.x - at.translation.x) / ms as f32;
    assert!(speed < -1.0, "{speed} m/s");
}

#[test]
fn after_the_blend_the_pose_is_the_new_state_alone() {
    let (compiled, mut machine, mut parameters, _) = switched(BlendMode::Inertial, 0.3);
    let rig = arm();
    // Most of the way through, almost nothing is left.
    for _ in 0..15 {
        frame(&compiled, &mut machine, &mut parameters);
    }
    let left = machine.inertia.as_ref().expect("still going");
    let most = left.offsets.largest_left(left.elapsed as f32, 0.3 / 5.0);
    assert!(most < 0.1, "{most}");
    for _ in 0..5 {
        frame(&compiled, &mut machine, &mut parameters);
    }
    assert!(machine.inertia.is_none(), "over after 0.3 s");
    let pose = machine.pose(&compiled, &rig, &parameters)[0];
    let mut alone = rig.rest_pose();
    compiled.sample(
        machine.current.state,
        machine.current.phase,
        &rig,
        &parameters,
        &mut alone,
    );
    assert_eq!(pose, alone[0]);
    assert!((pose.translation - Vec3::NEG_X).length() < 1e-5);
}

#[test]
fn switching_again_while_inertializing_is_continuous_too() {
    let (compiled, mut machine, mut parameters, _) = switched(BlendMode::Inertial, 0.3);
    for _ in 0..5 {
        frame(&compiled, &mut machine, &mut parameters);
    }
    parameters = go(false);
    let (before, after) = frame(&compiled, &mut machine, &mut parameters);
    assert_eq!(compiled.state_name(machine.current.state), "Slide");
    assert!((before.translation - after.translation).length() < 1e-4);
    assert!(before.rotation.angle_between(after.rotation) < 1e-3);
}

#[test]
fn a_crossfade_while_inertializing_does_not_jump() {
    // The second switch crossfades; what's left of the first one's offsets
    // stays on top of it.
    let compiled = machine(BlendMode::Inertial, 0.3);
    let rig = arm();
    let mut machine = Machine::new(&compiled);
    let mut parameters = go(true);
    for _ in 0..3 {
        frame(&compiled, &mut machine, &mut parameters);
    }
    assert!(machine.inertia.is_some());
    let before = machine.pose(&compiled, &rig, &parameters)[0];
    let slide = compiled.state_index("Slide").unwrap();
    machine.play(slide, 0.25);
    let after = machine.pose(&compiled, &rig, &parameters)[0];
    assert!((before.translation - after.translation).length() < 1e-5);
    assert!(machine.fade.is_some() && machine.inertia.is_some());
}

#[test]
fn without_a_rig_an_inertial_transition_crossfades() {
    // Layers over the base layer are evaluated without one.
    let compiled = machine(BlendMode::Inertial, 0.3);
    let mut machine = Machine::new(&compiled);
    let mut parameters = go(true);
    machine.advance(&compiled, None, &parameters, DT);
    machine.evaluate(&compiled, None, &mut parameters);
    assert!(machine.inertia.is_none());
    assert!(machine.fade.is_some());
}

#[test]
fn a_zero_blend_inertial_transition_cuts() {
    let (compiled, mut machine, mut parameters, _) = {
        let compiled = machine(BlendMode::Inertial, 0.0);
        let machine = Machine::new(&compiled);
        (compiled, machine, go(false), ())
    };
    frame(&compiled, &mut machine, &mut parameters);
    parameters = go(true);
    let (_, after) = frame(&compiled, &mut machine, &mut parameters);
    assert!(machine.inertia.is_none() && machine.fade.is_none());
    assert!((after.translation - Vec3::NEG_X).length() < 1e-5);
}

#[test]
fn the_blend_mode_is_saved_only_when_it_is_inertial() {
    let mut transition = TransitionDef::new("A", "B");
    let file = StateMachineFile {
        transitions: vec![transition.clone()],
        ..StateMachineFile::default()
    };
    assert!(!file.to_json().contains("blend_mode"));
    transition.blend_mode = BlendMode::Inertial;
    let file = StateMachineFile {
        transitions: vec![transition],
        ..StateMachineFile::default()
    };
    let json = file.to_json();
    assert!(json.contains("\"blend_mode\": \"Inertial\""), "{json}");
    let read = StateMachineFile::from_json(&json).unwrap();
    assert_eq!(read.transitions[0].blend_mode, BlendMode::Inertial);
}
