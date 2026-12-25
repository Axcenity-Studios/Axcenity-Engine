//! Phase 79: `FootPlacement`, with the real character controller and rays.

use std::path::Path;

use axcenity_anim::{Animators, ragdoll};
use axcenity_assets::{Assets, Rig};
use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector3, World};
use glam::{Quat, Vec3};

use super::{FRAME, solid};
use crate::{Controllers, MoveInput, foot_ground};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const HEIGHT: f32 = 3.78;

fn assets() -> Assets {
    Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"))
}

/// A skinned character whose feet are at `feet`, with an Animator (playing
/// nothing, so it holds its rest pose) and a third-person controller.
fn character(world: &mut World, feet: Vector3, placement: bool) -> InstanceId {
    let part = world.create(ClassName::MeshPart).unwrap();
    for (name, value) in [
        ("MeshId", Value::String(MODEL.into())),
        ("Size", Value::Vector3(Vector3::new(2.88, HEIGHT, 0.69))),
        (
            "Position",
            Value::Vector3(Vector3::new(feet.x, feet.y + HEIGHT * 0.5, feet.z)),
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
        .set_property(controller, "FootPlacement", Value::Bool(placement))
        .unwrap();
    world.set_parent(controller, Some(part)).unwrap();
    part
}

fn rig_of(assets: &Assets) -> std::sync::Arc<Rig> {
    assets.model_blocking(MODEL).unwrap().rig.clone().unwrap()
}

fn bone(rig: &Rig, name: &str) -> usize {
    rig.bone(name).unwrap()
}

/// Where each of these bones is in the world, as `animators` posed `part`.
fn joint(world: &World, animators: &Animators, rig: &Rig, part: InstanceId, index: usize) -> Vec3 {
    // A character nothing poses stands in its rest pose.
    let posed = animators.poses().get(&part).map(|posed| &**posed);
    ragdoll::bone_in_world(world, part, rig, posed, index)
        .unwrap()
        .to_scale_rotation_translation()
        .2
}

/// Where a bone rests in the world for a character at the origin.
fn resting(world: &World, rig: &Rig, part: InstanceId, index: usize) -> Vec3 {
    ragdoll::bone_in_world(world, part, rig, None, index)
        .unwrap()
        .to_scale_rotation_translation()
        .2
}

/// Steps the controller until it has settled, then the Animators.
fn settle(world: &mut World, assets: &Assets, animators: &mut Animators) {
    let mut controllers = Controllers::default();
    for _ in 0..30 {
        controllers.step(world, assets, MoveInput::default(), FRAME);
    }
    for _ in 0..30 {
        animators.update(world, assets, f64::from(FRAME));
    }
    assert!(animators.take_errors().is_empty());
}

#[test]
fn a_character_standing_on_stairs_has_both_feet_on_a_step_with_no_knee_bending_backwards() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    // Two steps, side by side: the right of the character (+X) is on the
    // upper one, with its middle, and the left of it is on one 0.4 lower.
    let tread = |world: &mut World, x: f32, top: f32| {
        solid(
            world,
            PartType::Block,
            Vector3::new(10.0, 2.0, 10.0),
            Vector3::new(x, top - 1.0, 0.0),
        );
    };
    tread(&mut world, 4.9, 0.0);
    tread(&mut world, -5.1, -0.4);
    let part = character(&mut world, Vector3::new(0.0, 0.0, 0.0), true);
    let (left, right) = (bone(&rig, "LeftFoot"), bone(&rig, "RightFoot"));
    let (upper, lower) = if resting(&world, &rig, part, left).x > 0.0 {
        (left, right)
    } else {
        (right, left)
    };
    assert!(
        resting(&world, &rig, part, lower).x < -0.1,
        "the feet are apart, on either side of the seam"
    );
    let rest_lower = resting(&world, &rig, part, lower);
    let rest_upper = resting(&world, &rig, part, upper);
    let rest_hips = resting(&world, &rig, part, bone(&rig, "Hips"));

    let mut animators = Animators::with_ground(foot_ground);
    settle(&mut world, &assets, &mut animators);

    let body_y = world
        .get(part)
        .unwrap()
        .property("Position")
        .unwrap()
        .as_vector3()
        .unwrap()
        .y;
    assert!(
        (body_y - HEIGHT * 0.5).abs() < 0.05,
        "the body stands on the upper step: {body_y}"
    );
    // Each ankle is as high over the step under it as it rests over flat
    // ground.
    let on_step = |foot: usize, rest: Vec3, top: f32| {
        let at = joint(&world, &animators, &rig, part, foot);
        assert!(
            (at.y - (rest.y + top)).abs() < 0.03,
            "the foot is on its step: {at} over {top} (rests at {rest})"
        );
    };
    on_step(upper, rest_upper, 0.0);
    on_step(lower, rest_lower, -0.4);
    let hips = joint(&world, &animators, &rig, part, bone(&rig, "Hips"));
    assert!(
        hips.y < rest_hips.y - 0.3,
        "the hips went down to match: {hips} from {rest_hips}"
    );

    // The knees point the way the toes do (+Z), not behind the leg.
    for (side, foot) in [("Left", left), ("Right", right)] {
        let top = joint(
            &world,
            &animators,
            &rig,
            part,
            bone(&rig, &format!("{side}UpperLeg")),
        );
        let knee = joint(
            &world,
            &animators,
            &rig,
            part,
            bone(&rig, &format!("{side}LowerLeg")),
        );
        let ankle = joint(&world, &animators, &rig, part, foot);
        let line = (ankle - top).normalize();
        let bend = (knee - top) - line * (knee - top).dot(line);
        assert!(
            bend.z > 0.0,
            "the {side} knee bends forward: {bend} (hip {top}, knee {knee}, ankle {ankle})"
        );
    }
}

#[test]
fn on_a_slope_each_foot_follows_the_ground_and_lies_along_it() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    let slope = solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 2.0, 20.0),
        Vector3::new(0.0, -1.0, 0.0),
    );
    world
        .set_property(
            slope,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 0.0, 15.0)),
        )
        .unwrap();
    let part = character(&mut world, Vector3::new(0.0, 0.0, 0.0), true);
    let foot = bone(&rig, "LeftFoot");
    let rest = resting(&world, &rig, part, foot);
    let rest_turn = ragdoll::bone_in_world(&world, part, &rig, None, foot)
        .unwrap()
        .to_scale_rotation_translation()
        .1;
    let mut animators = Animators::with_ground(foot_ground);
    settle(&mut world, &assets, &mut animators);

    // The slope's top: through the block's top centre, rising toward +X.
    let tilt = 15f32.to_radians();
    let top_at = |x: f32| -1.0 + tilt.cos() + (x + tilt.sin()) * tilt.tan();
    let at = joint(&world, &animators, &rig, part, foot);
    let expected = rest.y + top_at(at.x);
    assert!(
        (at.y - expected).abs() < 0.03,
        "the ankle follows the slope: {at}, expected height {expected}"
    );
    // It leans with the ground, about the 15 degrees of the slope.
    let turn = ragdoll::bone_in_world(
        &world,
        part,
        &rig,
        animators.poses().get(&part).map(|posed| &**posed),
        foot,
    )
    .unwrap()
    .to_scale_rotation_translation()
    .1;
    let lean: Quat = turn * rest_turn.inverse();
    let tilted = (lean * Vec3::Y).angle_between(Vec3::Y).to_degrees();
    assert!(
        (tilted - 15.0).abs() < 1.5,
        "the foot lies along the slope: {tilted} degrees"
    );
}

#[test]
fn feet_stay_with_the_animation_with_foot_placement_off_and_in_the_air() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(10.0, 2.0, 10.0),
        Vector3::new(4.9, -1.0, 0.0),
    );
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(10.0, 2.0, 10.0),
        Vector3::new(-5.1, -1.4, 0.0),
    );
    // Off: the left foot hangs over the lower step.
    let off = character(&mut world, Vector3::new(0.0, 0.0, 0.0), false);
    let foot = bone(&rig, "LeftFoot");
    let rest = resting(&world, &rig, off, foot);
    let mut animators = Animators::with_ground(foot_ground);
    settle(&mut world, &assets, &mut animators);
    let at = joint(&world, &animators, &rig, off, foot);
    assert!((at - rest).length() < 1e-2, "off: {at} rests at {rest}");

    // In the air, too high for any foot to find the ground: on, but still.
    let air = 12.0;
    let mut world = World::new();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(10.0, 2.0, 10.0),
        Vector3::new(0.0, -1.0, 0.0),
    );
    let part = character(&mut world, Vector3::new(0.0, air, 0.0), true);
    let rest = resting(&world, &rig, part, foot);
    let mut animators = Animators::with_ground(foot_ground);
    for _ in 0..3 {
        animators.update(&mut world, &assets, f64::from(FRAME));
    }
    let at = joint(&world, &animators, &rig, part, foot);
    assert!((at - rest).length() < 1e-2, "air: {at} rests at {rest}");
}

/// Moves the character `part` by `by` along the ground and runs the
/// Animators for `frames` frames.
fn shift(
    world: &mut World,
    assets: &Assets,
    animators: &mut Animators,
    part: InstanceId,
    by: Vector3,
    frames: usize,
) {
    let at = world
        .get(part)
        .and_then(|part| part.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(at.x + by.x, at.y + by.y, at.z + by.z)),
        )
        .unwrap();
    for _ in 0..frames {
        animators.update(world, assets, f64::from(FRAME));
    }
}

fn along_ground(a: Vec3, b: Vec3) -> f32 {
    Vec3::new(a.x - b.x, 0.0, a.z - b.z).length()
}

/// Foot locking: a foot down stays where it was put while the body moves a
/// little past it (a walk played slower than the character moves doesn't
/// slide it), and once the body has gone more than a share of the leg it's
/// let go and steps back under the character. With FootPlacement off it
/// slides with the body.
#[test]
fn a_foot_put_down_stays_put_as_the_body_moves_a_little_and_steps_after_it_goes_far() {
    let assets = assets();
    let rig = rig_of(&assets);
    let foot = bone(&rig, "LeftFoot");
    for placement in [true, false] {
        let mut world = World::new();
        solid(
            &mut world,
            PartType::Block,
            Vector3::new(20.0, 2.0, 20.0),
            Vector3::new(0.0, -1.0, 0.0),
        );
        let part = character(&mut world, Vector3::new(0.0, 0.0, 0.0), placement);
        let mut animators = Animators::with_ground(foot_ground);
        settle(&mut world, &assets, &mut animators);
        let put = joint(&world, &animators, &rig, part, foot);

        shift(
            &mut world,
            &assets,
            &mut animators,
            part,
            Vector3::new(0.2, 0.0, 0.0),
            10,
        );
        let at = joint(&world, &animators, &rig, part, foot);
        if placement {
            assert!(along_ground(at, put) < 0.03, "held: put at {put}, now {at}");
        } else {
            assert!(
                (along_ground(at, put) - 0.2).abs() < 0.01,
                "off, it slides with the body: put at {put}, now {at}"
            );
            continue;
        }

        shift(
            &mut world,
            &assets,
            &mut animators,
            part,
            Vector3::new(1.5, 0.0, 0.0),
            30,
        );
        let at = joint(&world, &animators, &rig, part, foot);
        let under = resting(&world, &rig, part, foot);
        assert!(
            along_ground(at, under) < 0.05,
            "let go, it stepped under the body: {at}, rests at {under}"
        );
    }
}

/// A foot held on a part moves with that part: a character on a moving
/// platform keeps its feet where they stand on it.
#[test]
fn a_held_foot_rides_the_part_it_stands_on() {
    let assets = assets();
    let rig = rig_of(&assets);
    let foot = bone(&rig, "LeftFoot");
    let mut world = World::new();
    let platform = solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 2.0, 20.0),
        Vector3::new(0.0, -1.0, 0.0),
    );
    let part = character(&mut world, Vector3::new(0.0, 0.0, 0.0), true);
    let mut animators = Animators::with_ground(foot_ground);
    settle(&mut world, &assets, &mut animators);
    let put = joint(&world, &animators, &rig, part, foot);
    // Platform and character move on together, a little each frame, well
    // past where a foot held in the world would be let go.
    for _ in 0..40 {
        world
            .set_property(
                platform,
                "Position",
                Value::Vector3(
                    world
                        .get(platform)
                        .and_then(|p| p.property("Position"))
                        .and_then(Value::as_vector3)
                        .map(|at| Vector3::new(at.x + 0.05, at.y, at.z))
                        .unwrap(),
                ),
            )
            .unwrap();
        shift(
            &mut world,
            &assets,
            &mut animators,
            part,
            Vector3::new(0.05, 0.0, 0.0),
            1,
        );
    }
    let at = joint(&world, &animators, &rig, part, foot);
    let carried = put + Vec3::new(2.0, 0.0, 0.0);
    assert!(
        along_ground(at, carried) < 0.03,
        "rode the platform: put at {put}, now {at}, carried to {carried}"
    );
}

/// Step smoothing: the controller puts its box onto a step in one frame,
/// but the hips don't jump with it. They rise (or, stepping down, sink)
/// over a short moment and end where the box puts them.
#[test]
fn the_hips_ease_up_and_down_a_step_the_box_jumps_onto() {
    let assets = assets();
    let rig = rig_of(&assets);
    let hips = bone(&rig, "Hips");
    let mut world = World::new();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(40.0, 2.0, 40.0),
        Vector3::new(0.0, -1.0, 0.0),
    );
    // A step 0.8 high, from z = 1.5 on.
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(40.0, 0.8, 20.0),
        Vector3::new(0.0, 0.4, 11.5),
    );
    let part = character(&mut world, Vector3::new(0.0, 0.0, 0.0), true);
    let mut animators = Animators::with_ground(foot_ground);
    settle(&mut world, &assets, &mut animators);
    let low = joint(&world, &animators, &rig, part, hips).y;

    for (by, from, to) in [(0.8, low, low + 0.8), (-0.8, low + 0.8, low)] {
        shift(
            &mut world,
            &assets,
            &mut animators,
            part,
            Vector3::new(0.0, by, 3.0 * by.signum()),
            1,
        );
        let first = joint(&world, &animators, &rig, part, hips).y;
        assert!(
            (first - from).abs() < 0.3,
            "the hips didn't jump the step ({by}): {from} then {first}"
        );
        for _ in 0..60 {
            animators.update(&mut world, &assets, f64::from(FRAME));
        }
        let settled = joint(&world, &animators, &rig, part, hips).y;
        assert!(
            (settled - to).abs() < 0.03,
            "the hips settled where the box puts them ({by}): {settled}, wanted {to}"
        );
    }
}
