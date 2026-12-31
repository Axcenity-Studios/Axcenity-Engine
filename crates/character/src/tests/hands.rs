//! `HandPlacement` (2026-12-25): hands go on walls and rails beside the
//! character.

use axcenity_anim::{Animators, ragdoll};
use axcenity_assets::{Assets, Rig};
use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector3, World};
use glam::Vec3;

use super::{FRAME, solid};
use crate::foot_ground;

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const HEIGHT: f32 = 3.78;

fn assets() -> Assets {
    Assets::new(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"),
    )
}

fn character(world: &mut World, hands: bool) -> InstanceId {
    solid(
        world,
        PartType::Block,
        Vector3::new(400.0, 2.0, 400.0),
        Vector3::new(0.0, -1.0, 0.0),
    );
    let part = world.create(ClassName::MeshPart).unwrap();
    for (name, value) in [
        ("MeshId", Value::String(MODEL.into())),
        ("Size", Value::Vector3(Vector3::new(2.88, HEIGHT, 0.69))),
        (
            "Position",
            Value::Vector3(Vector3::new(0.0, HEIGHT * 0.5, 0.0)),
        ),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(part, name, value).unwrap();
    }
    world.set_parent(part, Some(world.workspace())).unwrap();
    let animator = world.create(ClassName::Animator).unwrap();
    world.set_parent(animator, Some(part)).unwrap();
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world
        .set_property(controller, "HandPlacement", Value::Bool(hands))
        .unwrap();
    world.set_parent(controller, Some(part)).unwrap();
    part
}

fn rig_of(assets: &Assets) -> std::sync::Arc<Rig> {
    assets.model_blocking(MODEL).unwrap().rig.clone().unwrap()
}

fn joint(
    world: &World,
    animators: Option<&Animators>,
    rig: &Rig,
    part: InstanceId,
    name: &str,
) -> Vec3 {
    let posed = animators
        .and_then(|animators| animators.poses().get(&part))
        .map(|posed| &**posed);
    ragdoll::bone_in_world(world, part, rig, posed, rig.bone(name).unwrap())
        .unwrap()
        .to_scale_rotation_translation()
        .2
}

struct Body {
    left: Vec3,
    shoulder: [Vec3; 2],
    reach: f32,
}

fn body(world: &World, rig: &Rig, part: InstanceId) -> Body {
    let at = |name| joint(world, None, rig, part, name);
    let toe = rig
        .bones
        .iter()
        .position(|bone| bone.parent == rig.bone("LeftFoot"))
        .unwrap();
    let toward = at(&rig.bones[toe].name) - at("LeftFoot");
    let ahead = Vec3::new(toward.x, 0.0, toward.z).normalize();
    let reach = at("LeftUpperArm").distance(at("LeftLowerArm"))
        + at("LeftLowerArm").distance(at("LeftHand"));
    Body {
        left: Vec3::Y.cross(ahead),
        shoulder: [at("LeftUpperArm"), at("RightUpperArm")],
        reach,
    }
}

fn run(world: &mut World, assets: &Assets, animators: &mut Animators, frames: usize) {
    for _ in 0..frames {
        animators.update(world, assets, f64::from(FRAME));
    }
    assert!(animators.take_errors().is_empty());
}

/// A wall whose face is `distance` from the left shoulder, to the left.
fn wall_left(world: &mut World, body: &Body, distance: f32) {
    let face = body.shoulder[0] + body.left * distance;
    let centre = face + body.left * 0.5;
    let size = if body.left.x.abs() > 0.5 {
        Vector3::new(1.0, 12.0, 20.0)
    } else {
        Vector3::new(20.0, 12.0, 1.0)
    };
    solid(
        world,
        PartType::Block,
        size,
        Vector3::new(centre.x, 6.0, centre.z),
    );
}

#[test]
fn a_hand_goes_flat_on_a_wall_close_beside_the_character_and_not_on_one_out_of_reach() {
    let assets = assets();
    let rig = rig_of(&assets);
    for (distance_share, on, expect) in [(0.6, true, true), (1.3, true, false), (0.6, false, false)]
    {
        let mut world = World::new();
        let part = character(&mut world, on);
        let body = body(&world, &rig, part);
        wall_left(&mut world, &body, body.reach * distance_share);
        let mut animators = Animators::with_ground(foot_ground);
        run(&mut world, &assets, &mut animators, 60);
        let hand = joint(&world, Some(&animators), &rig, part, "LeftHand");
        let rest_hand = joint(&world, None, &rig, part, "LeftHand");
        let into = (hand - body.shoulder[0]).dot(body.left);
        let wall = body.reach * distance_share;
        if expect {
            assert!(
                (into - wall).abs() < body.reach * 0.12,
                "the left hand is at the wall: {into} out of the shoulder, wall at {wall}"
            );
            assert!(
                hand.y < body.shoulder[0].y && hand.y > body.shoulder[0].y - body.reach * 0.5,
                "a little below the shoulder: {} vs {}",
                hand.y,
                body.shoulder[0].y
            );
            // The palm faces the wall (the palm side: fingers x knuckles,
            // little to index, for a left hand; at rest it faces down).
            let palm = |animators: Option<&Animators>| {
                let at = |name| joint(&world, animators, &rig, part, name);
                let fingers = (at("LeftMiddleProximal") - at("LeftHand")).normalize();
                let across = at("LeftIndexProximal") - at("LeftLittleProximal");
                fingers.cross(across).normalize()
            };
            assert!(
                palm(None).y < -0.5,
                "at rest the palm is down: {}",
                palm(None)
            );
            let palm = palm(Some(&animators));
            assert!(palm.dot(body.left) > 0.7, "the palm is to the wall: {palm}");
            let right = joint(&world, Some(&animators), &rig, part, "RightHand");
            let rest_right = joint(&world, None, &rig, part, "RightHand");
            assert!(
                right.distance(rest_right) < 1e-3,
                "the right hand is left alone"
            );
        } else {
            assert!(
                hand.distance(rest_hand) < 1e-3,
                "{distance_share} {on}: the hand stays: {hand} rests at {rest_hand}"
            );
        }
    }
}

#[test]
fn a_hand_rests_on_a_rail_at_waist_height_beside_the_character() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    let part = character(&mut world, true);
    let body = body(&world, &rig, part);
    // A rail beside the right hip, its top 0.7 of an arm below the shoulder.
    let right = -body.left;
    let top = body.shoulder[1].y - body.reach * 0.7;
    let centre = body.shoulder[1] + right * (body.reach * 0.3);
    let size = if right.x.abs() > 0.5 {
        Vector3::new(0.3, 0.2, 10.0)
    } else {
        Vector3::new(10.0, 0.2, 0.3)
    };
    solid(
        &mut world,
        PartType::Block,
        size,
        Vector3::new(centre.x, top - 0.1, centre.z),
    );
    let mut animators = Animators::with_ground(foot_ground);
    run(&mut world, &assets, &mut animators, 60);
    let hand = joint(&world, Some(&animators), &rig, part, "RightHand");
    assert!(
        (hand.y - top).abs() < body.reach * 0.12,
        "the right hand rests on the rail: {} with its top at {top}",
        hand.y
    );
    let out = (hand - body.shoulder[1]).dot(right);
    assert!(out > 0.0, "out over the rail: {out}");
}

/// The Animator in the character `part`.
fn animator_of(world: &World, part: InstanceId) -> InstanceId {
    world
        .get(part)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&child| world.get(child).unwrap().class() == ClassName::Animator)
        .unwrap()
}

/// Says the character `part` moves as `kind` (at `phase`) holding a ledge
/// whose edge is `edge` (its top's height) facing back toward it.
fn hold(
    world: &mut World,
    part: InstanceId,
    kind: axcenity_core::locomotion::MoveKind,
    phase: Option<f32>,
    edge: Vec3,
    ahead: Vec3,
) {
    use axcenity_core::locomotion::{Ledge, MoveFrame};
    let animator = animator_of(world, part);
    let vector = |v: Vec3| Vector3::new(v.x, v.y, v.z);
    let normal = -ahead;
    let ledge = Ledge {
        part,
        edge: vector(edge),
        normal: vector(normal),
        along: vector(normal.cross(Vec3::Y)),
        top: edge.y,
        height: edge.y,
        depth: None,
        land: None,
        let_go: None,
        hand_in: None,
        across: None,
    };
    world.animator_mut(animator).unwrap().movement = Some(MoveFrame {
        kind,
        phase,
        ledge: Some(ledge),
        ..Default::default()
    });
}

/// While the movement record says the character hangs from a ledge, both
/// hands go on its top, a shoulder apart, palms down (a hang's wrists just
/// in front of its face, 2026-12-29); a vault goes over on
/// one, the other left as the take has it (2026-12-29); past the point of
/// a vault where it lets go, neither is on it.
#[test]
fn hanging_from_a_ledge_puts_both_hands_on_its_top_and_a_vault_one_till_it_lets_go() {
    use axcenity_core::locomotion::MoveKind;
    let assets = assets();
    let rig = rig_of(&assets);
    for (kind, phase, held) in [
        (MoveKind::Hang, None, true),
        (MoveKind::Vault, Some(0.3), true),
        (MoveKind::Vault, Some(0.8), false),
    ] {
        let mut world = World::new();
        let part = character(&mut world, true);
        let body = body(&world, &rig, part);
        let ahead = body.left.cross(Vec3::Y);
        let middle = (body.shoulder[0] + body.shoulder[1]) * 0.5;
        let edge = middle + ahead * (body.reach * 0.4) + Vec3::Y * (body.reach * 0.45);
        hold(&mut world, part, kind, phase, edge, ahead);
        let mut animators = Animators::with_ground(foot_ground);
        run(&mut world, &assets, &mut animators, 30);
        let hands =
            ["LeftHand", "RightHand"].map(|name| joint(&world, Some(&animators), &rig, part, name));
        let rest = ["LeftHand", "RightHand"].map(|name| joint(&world, None, &rig, part, name));
        if !held {
            for (hand, rest) in hands.iter().zip(&rest) {
                assert!(hand.distance(*rest) < 1e-3, "{kind:?} {phase:?}: let go");
            }
            continue;
        }
        if kind == MoveKind::Vault {
            let on: Vec<bool> = hands
                .iter()
                .zip(&rest)
                .map(|(hand, rest)| hand.distance(*rest) > 1e-3)
                .collect();
            assert_eq!(
                on.iter().filter(|on| **on).count(),
                1,
                "{kind:?}: one hand {on:?}"
            );
            let hand = if on[0] { hands[0] } else { hands[1] };
            assert!(
                (hand.y - edge.y).abs() < body.reach * 0.12,
                "{kind:?}: the hand on the top ({} vs {})",
                hand.y,
                edge.y
            );
            continue;
        }
        for hand in hands {
            assert!(
                (hand.y - edge.y).abs() < body.reach * 0.12,
                "{kind:?}: a hand on the top ({} vs {})",
                hand.y,
                edge.y
            );
            // A hang's wrists are just in front of the face (the heels of
            // the hands on the edge); a climb's on the top.
            let onto = (hand - edge).dot(ahead);
            let at_edge = if matches!(kind, MoveKind::Hang | MoveKind::Shimmy) {
                -0.12 * body.reach..0.0
            } else {
                -0.05 * body.reach..body.reach * 0.2
            };
            assert!(at_edge.contains(&onto), "{kind:?}: at the edge: {onto}");
        }
        let apart = (hands[0] - hands[1]).dot(body.left);
        let shoulders = body.shoulder[0].distance(body.shoulder[1]);
        assert!(
            (apart - shoulders).abs() < shoulders * 0.25,
            "{kind:?}: left on the left, a shoulder apart: {apart} vs {shoulders}"
        );
    }
}

/// A fight move that owns the pose takes the hands off a wall.
#[test]
fn a_fight_move_takes_the_hand_off_a_wall() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    let part = character(&mut world, true);
    let body = body(&world, &rig, part);
    wall_left(&mut world, &body, body.reach * 0.6);
    let animator = animator_of(&world, part);
    world.animator_mut(animator).unwrap().combat_weight = 1.0;
    let mut animators = Animators::with_ground(foot_ground);
    run(&mut world, &assets, &mut animators, 60);
    let hand = joint(&world, Some(&animators), &rig, part, "LeftHand");
    let rest = joint(&world, None, &rig, part, "LeftHand");
    assert!(hand.distance(rest) < 1e-3, "{hand} rests at {rest}");
}

/// A hang whose top is a little past the arms' length lifts the shoulders
/// to it: the hands hold its corner, not lower down in the wall. A top below
/// the shoulders and out of reach (a low wall vaulted over, the end of a
/// climb up) isn't reached for.
#[test]
fn a_hang_just_past_arms_length_lifts_the_shoulders_and_a_low_top_is_left() {
    use axcenity_core::locomotion::MoveKind;
    let assets = assets();
    let rig = rig_of(&assets);
    for (kind, phase, up, held) in [
        (MoveKind::Hang, None, 1.17, true),
        (MoveKind::Vault, Some(0.3), -1.3, false),
    ] {
        let mut world = World::new();
        let part = character(&mut world, true);
        let body = body(&world, &rig, part);
        let ahead = body.left.cross(Vec3::Y);
        let middle = (body.shoulder[0] + body.shoulder[1]) * 0.5;
        // The hand goes a little onto the top and a palm's thickness up.
        let edge = middle + ahead * (body.reach * 0.06) + Vec3::Y * (body.reach * (up - 0.06));
        hold(&mut world, part, kind, phase, edge, ahead);
        let mut animators = Animators::with_ground(foot_ground);
        run(&mut world, &assets, &mut animators, 30);
        for name in ["LeftHand", "RightHand"] {
            let hand = joint(&world, Some(&animators), &rig, part, name);
            let rest = joint(&world, None, &rig, part, name);
            if held {
                // Round the corner: the hand's joint a little under the
                // top, out in front of the face (2026-12-29).
                let on = edge.y + body.reach * 0.06 - body.reach * 0.127;
                assert!(
                    (hand.y - on).abs() < body.reach * 0.02,
                    "{name}: on the top ({} vs {on})",
                    hand.y
                );
            } else {
                assert!(hand.distance(rest) < 1e-3, "{name}: not reached for");
            }
        }
    }
}

/// A hand on a wall lies open on it: every finger joint of the left hand
/// sits a finger's thickness off the wall's face, none behind it (the clip
/// it walks with carries a loose fist).
#[test]
fn a_hand_on_a_wall_lies_open_with_its_fingers_along_it() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    let part = character(&mut world, true);
    let body = body(&world, &rig, part);
    let distance = body.reach * 0.6;
    let face = body.shoulder[0] + body.left * distance;
    wall_left(&mut world, &body, distance);
    let mut animators = Animators::with_ground(foot_ground);
    run(&mut world, &assets, &mut animators, 60);
    for finger in ["Index", "Middle", "Ring", "Little"] {
        for segment in ["Proximal", "Intermediate", "Distal"] {
            let name = format!("Left{finger}{segment}");
            let at = joint(&world, Some(&animators), &rig, part, &name);
            let off = (face - at).dot(body.left);
            assert!(
                (0.0..body.reach * 0.08).contains(&off),
                "{name} lies along the wall: {off} off it"
            );
        }
    }
}
