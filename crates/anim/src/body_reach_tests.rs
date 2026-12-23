//! Character realism stage 4: hands and feet that reach with the whole
//! body (`body_reach.rs`), on the default humanoid playing its idle.

use std::path::Path;

use axcenity_assets::{Assets, Rig};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::anatomy::Anatomy;
use crate::body_reach::{BodyGoal, lean_toward};
use crate::limb::{Limb, Reach, reach_limb};
use crate::retarget::Side;
use crate::{Animators, ragdoll};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const STATE_MACHINE: &str = "assets/animations/Dummy/Dummy.statemachine.json";
const FRAME: f64 = 1.0 / 60.0;

fn assets() -> Assets {
    Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"))
}

/// A standing character at the origin facing +Z, playing the idle.
fn character(world: &mut World) -> InstanceId {
    let part = world.create(ClassName::MeshPart).unwrap();
    world
        .set_property(part, "MeshId", Value::String(MODEL.into()))
        .unwrap();
    world
        .set_property(part, "Size", Value::Vector3(Vector3::new(2.88, 3.78, 0.69)))
        .unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    let animator = world.create(ClassName::Animator).unwrap();
    world
        .set_property(
            animator,
            "StateMachine",
            Value::String(STATE_MACHINE.into()),
        )
        .unwrap();
    world.set_parent(animator, Some(part)).unwrap();
    part
}

/// A hand or foot `end` of `part` reaching for a marker at `goal`.
fn reach(world: &mut World, part: InstanceId, end: &str, goal: Vec3, with_body: bool) {
    let marker = world.create(ClassName::Part).unwrap();
    world
        .set_property(
            marker,
            "Position",
            Value::Vector3(Vector3::new(goal.x, goal.y, goal.z)),
        )
        .unwrap();
    world.set_parent(marker, Some(world.workspace())).unwrap();
    let ik = world.create(ClassName::IKControl).unwrap();
    for (name, value) in [
        ("Type", Value::String("Position".into())),
        ("EndEffector", Value::String(end.into())),
        ("Target", Value::Instance(Some(marker))),
        ("SmoothTime", Value::Number(0.0)),
        ("ReachWithBody", Value::Bool(with_body)),
    ] {
        world.set_property(ik, name, value).unwrap();
    }
    world.set_parent(ik, Some(part)).unwrap();
}

/// Where `bones` are in the world after a few frames of `world`.
struct Posed {
    at: Vec<Vec3>,
}

fn pose(world: &mut World, part: InstanceId, rig: &Rig, bones: &[usize]) -> Posed {
    let assets = assets();
    let mut animators = Animators::new();
    for _ in 0..3 {
        animators.update(world, &assets, FRAME);
    }
    assert!(animators.take_errors().is_empty());
    let posed = animators.poses().get(&part).expect("posed").clone();
    let at = bones
        .iter()
        .map(|&bone| {
            ragdoll::bone_in_world(world, part, rig, Some(&*posed), bone)
                .unwrap()
                .w_axis
                .truncate()
        })
        .collect();
    Posed { at }
}

fn rig() -> std::sync::Arc<Rig> {
    assets().model_blocking(MODEL).unwrap().rig.clone().unwrap()
}

/// The bones the tests watch: the right hand, both feet, the hips.
fn watched(rig: &Rig) -> Vec<usize> {
    ["RightHand", "LeftFoot", "RightFoot", "Hips"]
        .iter()
        .map(|name| rig.bone(name).unwrap())
        .collect()
}

/// The idle's places of [`watched`] with no reach, and with the right hand
/// reaching for `goal`, the body helping or not.
fn reaching(goal: Vec3, with_body: bool) -> (Posed, Posed) {
    let rig = rig();
    let bones = watched(&rig);
    let mut world = World::new();
    let part = character(&mut world);
    let idle = pose(&mut world, part, &rig, &bones);
    let mut world = World::new();
    let part = character(&mut world);
    reach(&mut world, part, "RightHand", goal, with_body);
    (idle, pose(&mut world, part, &rig, &bones))
}

#[test]
fn a_hand_reaching_past_its_arm_leans_the_body_and_keeps_the_feet_planted() {
    // The idle's right shoulder is at about (-0.39, 1.03, 0.12) and its arm
    // about a unit long: a goal two units ahead at chest height, and one
    // near the floor in front (the feet are at -1.7).
    for goal in [Vec3::new(-0.4, 0.9, 1.9), Vec3::new(-0.4, -1.1, 0.9)] {
        let (idle, alone) = reaching(goal, false);
        let (_, helped) = reaching(goal, true);
        let short = alone.at[0].distance(goal);
        let off = helped.at[0].distance(goal);
        assert!(short > 0.5, "the arm alone falls short: {short}");
        assert!(off < 0.02, "with the body it gets there: {off} for {goal}");
        for foot in [1, 2] {
            let moved = helped.at[foot].distance(idle.at[foot]);
            assert!(moved < 0.01, "the feet stay planted: {moved} for {goal}");
        }
        if goal.y < 0.0 {
            let lowered = idle.at[3].y - helped.at[3].y;
            assert!(lowered > 0.2, "it crouches: hips down {lowered}");
        }
    }
}

#[test]
fn a_hand_already_within_reach_moves_nothing_but_the_arm() {
    // Near where the idle has the hand: the arm reaches alone either way.
    let goal = Vec3::new(-0.6, 0.3, 0.7);
    let (_, alone) = reaching(goal, false);
    let (_, helped) = reaching(goal, true);
    for (a, b) in alone.at.iter().zip(&helped.at) {
        assert!(a.distance(*b) < 1e-4, "{a} vs {b}");
    }
}

#[test]
fn the_body_bends_within_its_joints_limits_and_a_foot_reach_moves_the_hips() {
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    let world = |pose: &[axcenity_assets::BoneTransform]| rig.world(pose);
    let at = |pose: &[axcenity_assets::BoneTransform], name: &str| {
        world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
    };
    let rest = rig.rest_pose();
    let shoulder = at(&rest, "RightUpperArm");
    let foot = at(&rest, "RightFoot");
    let length = shoulder.distance(at(&rest, "RightLowerArm"))
        + at(&rest, "RightLowerArm").distance(at(&rest, "RightHand"));
    let leg = at(&rest, "RightUpperLeg").distance(at(&rest, "RightLowerLeg"))
        + at(&rest, "RightLowerLeg").distance(foot);
    // A hand far down and ahead, past what the spine alone gives.
    let low = shoulder + anatomy.ahead * length * 0.8 - anatomy.up * length * 2.0;
    // A foot stepping far ahead, past its leg.
    let step = foot + anatomy.ahead * leg * 0.9 + anatomy.up * leg * 0.4;
    for goal in [
        BodyGoal {
            limb: Limb::Arm(Side::Right),
            target: low,
        },
        BodyGoal {
            limb: Limb::Leg(Side::Right),
            target: step,
        },
    ] {
        let mut pose = rest.clone();
        lean_toward(&anatomy, &rig, &mut pose, &[goal]);
        let reached = reach_limb(&anatomy, &rig, &mut pose, goal.limb, Reach::to(goal.target));
        let end = match goal.limb {
            Limb::Arm(_) => "RightHand",
            Limb::Leg(_) => "RightFoot",
        };
        let off = at(&pose, end).distance(goal.target);
        assert!(reached || off < 0.01 * length, "{goal:?} missed by {off}");
        // The planted leg reaches as foot placement does (a plain two-bone
        // reach on the animation's bend), so its knee may read a few
        // hundredths of a degree off its hinge.
        let past: Vec<_> = anatomy
            .violations(&rig, &pose)
            .into_iter()
            .filter(|(_, degrees)| *degrees > 0.1)
            .collect();
        assert_eq!(past, vec![], "{goal:?}");
        if let Limb::Leg(_) = goal.limb {
            let hips = at(&pose, "Hips").distance(at(&rest, "Hips"));
            assert!(hips > 0.02 * leg, "the hips move toward the step: {hips}");
        }
        // The other foot stays where it was.
        let left = at(&pose, "LeftFoot").distance(at(&rest, "LeftFoot"));
        assert!(left < 1e-3 * leg, "the left foot moved {left}");
    }
}
