//! A Ragdoll in an animated MeshPart: whether it's on, its settings, and
//! running it in place of the pose while it is.

use super::*;

/// Whether the Ragdoll `ragdoll` is on.
pub(super) fn is_on(world: &World, ragdoll: InstanceId) -> bool {
    world
        .get(ragdoll)
        .and_then(|r| r.property("Enabled"))
        .and_then(Value::as_bool)
        == Some(true)
}

/// The pose of the MeshPart `owner` with its Ragdoll `ragdoll`, over the
/// Animator's `base` pose. While it's on, physics moves the bodies and they
/// pose their bones, and the MeshPart follows the first body (the hips)
/// across the ground. Once it's off, the pose blends from the ragdoll's last
/// back to `base` over `BlendTime` seconds, and the bodies follow the pose,
/// so they're where the animation is when it's turned on again.
pub(super) fn run_ragdoll(
    world: &mut World,
    owner: InstanceId,
    ragdoll: InstanceId,
    rig: &Rig,
    base: axcenity_assets::Pose,
    run: &mut RagdollRun,
    dt: f64,
) -> axcenity_assets::Pose {
    let bodies = ragdoll::bodies(world, ragdoll, rig);
    if is_on(world, ragdoll) {
        let root = bodies.first().and_then(|body| {
            let at = world.get(body.part)?.property("Position")?.as_vector3()?;
            Some(Vec3::new(at.x, at.y, at.z))
        });
        if let (Some(now), Some(before), true) = (root, run.root_at, run.on) {
            let travel = now - before;
            if let Some(at) = world
                .get(owner)
                .and_then(|p| p.property("Position"))
                .and_then(Value::as_vector3)
                && travel.is_finite()
            {
                let moved = Vector3::new(at.x + travel.x, at.y, at.z + travel.z);
                let _ = world.set_property(owner, "Position", Value::Vector3(moved));
            }
        }
        run.root_at = root;
        run.on = true;
        run.since = 0.0;
        run.flinch = Default::default();
        let Some(place) = ragdoll::placement(world, owner, rig) else {
            return base;
        };
        // A powered ragdoll's joints pull toward the animation under it.
        let strength = world
            .get(ragdoll)
            .and_then(|r| r.property("Strength"))
            .and_then(Value::as_number)
            .filter(|s| s.is_finite())
            .unwrap_or(0.0)
            .clamp(0.0, 1.0) as f32;
        ragdoll::drive(
            world,
            ragdoll,
            ragdoll::Animated {
                rig,
                place,
                pose: &base,
                bodies: &bodies,
            },
            strength,
            &mut run.undriven,
        );
        let pose = ragdoll::pose_from_bodies(world, rig, place, &base, &bodies);
        run.face_down = bodies
            .first()
            .is_some_and(|hips| ragdoll::faces_down(rig, place, &pose, hips.bone));
        run.held = Some(pose.clone());
        return pose;
    }
    if run.on {
        // Physics takes the MeshPart back from rest.
        run.on = false;
        if let Some(place) = ragdoll::placement(world, owner, rig) {
            ragdoll::drive(
                world,
                ragdoll,
                ragdoll::Animated {
                    rig,
                    place,
                    pose: &base,
                    bodies: &bodies,
                },
                0.0,
                &mut run.undriven,
            );
        }
        run.root_at = None;
        let still = Value::Vector3(Vector3::new(0.0, 0.0, 0.0));
        let _ = world.set_property(owner, "AssemblyLinearVelocity", still.clone());
        let _ = world.set_property(owner, "AssemblyAngularVelocity", still);
    }
    let blend_time = world
        .get(ragdoll)
        .and_then(|r| r.property("BlendTime"))
        .and_then(Value::as_number)
        .filter(|t| t.is_finite())
        .unwrap_or(0.0)
        .max(0.0);
    let mut pose = base;
    if let Some(held) = &run.held {
        run.since += dt;
        let weight = if blend_time > 0.0 {
            1.0 - run.since / blend_time
        } else {
            0.0
        };
        if weight > 0.0 {
            for (bone, from) in pose.iter_mut().zip(held) {
                *bone = bone.lerp(from, weight as f32);
            }
        } else {
            run.held = None;
        }
    }
    let hits = world
        .ragdoll_mut(ragdoll)
        .map(|state| std::mem::take(&mut state.hits))
        .unwrap_or_default();
    if let Some(place) = ragdoll::placement(world, owner, rig) {
        if !hits.is_empty() {
            let strength = world
                .get(ragdoll)
                .and_then(|r| r.property("HitReaction"))
                .and_then(Value::as_number)
                .filter(|s| s.is_finite())
                .unwrap_or(1.0)
                .max(0.0) as f32;
            let joints: Vec<glam::Mat4> = rig.world(&pose).into_iter().map(|m| place * m).collect();
            let hit_bodies = ragdoll::hit_bodies(world, &bodies);
            for hit in hits {
                let bone = bodies.iter().find(|b| b.part == hit.body).map(|b| b.bone);
                let Some(body) = hit_bodies.iter().find(|b| Some(b.bone) == bone) else {
                    continue;
                };
                let point = hit.point.map_or(body.centre, ragdoll::to_vec3);
                let blow = crate::hit_reaction::Blow {
                    bone: body.bone,
                    point,
                    impulse: ragdoll::to_vec3(hit.impulse),
                };
                run.flinch.hit(rig, &joints, &hit_bodies, blow, strength);
            }
        }
        run.flinch.step(dt as f32);
        run.flinch.apply(rig, place, &mut pose);
        for (part, position, rotation) in ragdoll::body_places(rig, place, &pose, &bodies) {
            ragdoll::move_body(world, part, position, rotation, dt);
        }
    }
    pose
}

/// `Enabled` and `Speed` of an Animator or Animation.
pub(super) fn settings(world: &World, id: InstanceId) -> (bool, f64) {
    let Some(instance) = world.get(id) else {
        return (true, 1.0);
    };
    let enabled = instance.property("Enabled").and_then(Value::as_bool) != Some(false);
    let speed = instance
        .property("Speed")
        .and_then(Value::as_number)
        .filter(|speed| speed.is_finite())
        .unwrap_or(1.0);
    (enabled, speed)
}
