//! Pushing loose parts (advanced physics AP2a, EA05-05): `PushForce`.

use super::*;

/// The frame loop's order for one frame: the character, holding it still
/// for physics, the riders, then physics.
fn frame(
    world: &mut World,
    controllers: &mut Controllers,
    physics: &mut Physics,
    input: MoveInput,
) {
    let assets = Assets::default();
    controllers.step(world, &assets, input, FRAME);
    controllers.keep_kinematic(world);
    physics.add_riders(controllers.riders(world));
    physics.step(world, f64::from(FRAME));
}

/// A loose Plastic block of `size` resting on the floor at `x`, `z`.
fn crate_at(world: &mut World, size: Vector3, x: f32, z: f32) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Size", Value::Vector3(size))
        .unwrap();
    world
        .set_property(
            id,
            "Position",
            Value::Vector3(Vector3::new(x, 0.5 * size.y, z)),
        )
        .unwrap();
    id
}

/// Walks the [`standing`] character (WalkSpeed 16, `PushForce` as given)
/// toward -Z into a crate of `size` just ahead of it for one second.
/// Returns how far the crate went toward -Z, how far the character went,
/// and the controllers.
fn push_for_a_second(push_force: Option<f64>, size: Vector3) -> (f32, f32, Controllers) {
    let (mut world, controller, body) = standing();
    set(&mut world, controller, "WalkSpeed", 16.0);
    if let Some(force) = push_force {
        set(&mut world, controller, "PushForce", force);
    }
    // Its near face 0.5 units in front of the body's.
    let crate_id = crate_at(&mut world, size, 0.0, -1.5 - 0.5 * size.z);
    let mut controllers = Controllers::default();
    let mut physics = Physics::new();
    for _ in 0..10 {
        frame(
            &mut world,
            &mut controllers,
            &mut physics,
            MoveInput::default(),
        );
    }
    let (crate_start, body_start) = (pos(&world, crate_id), pos(&world, body));
    for _ in 0..60 {
        frame(&mut world, &mut controllers, &mut physics, forward());
    }
    (
        crate_start.z - pos(&world, crate_id).z,
        body_start.z - pos(&world, body).z,
        controllers,
    )
}

#[test]
fn a_character_with_a_push_force_pushes_a_plastic_crate_ahead() {
    let (pushed, walked, _) = push_for_a_second(Some(1500.0), Vector3::new(1.0, 1.0, 1.0));
    // EA05-05: at least 2 units in a second at WalkSpeed 16.
    assert!(pushed >= 2.0, "the crate went {pushed}");
    assert!(walked >= 2.0, "the character went {walked}");
    // Never faster than the character walks.
    assert!(pushed <= 16.0 + 1.5, "the crate went {pushed}");
}

#[test]
fn a_crate_far_heavier_than_the_push_holds() {
    // 10 × 10 × 10 of Plastic: a mass of 1,000.
    let (pushed, walked, _) = push_for_a_second(Some(1500.0), Vector3::new(10.0, 10.0, 10.0));
    assert!(pushed.abs() < 0.05, "the crate went {pushed}");
    assert!(walked < 1.0, "the character went {walked}");
}

#[test]
fn without_a_push_force_a_loose_crate_is_a_wall_as_before() {
    // A tall crate: a 1-unit one is a step it climbs, as before.
    let (pushed, walked, mut controllers) = push_for_a_second(None, Vector3::new(1.0, 3.0, 1.0));
    assert!(pushed.abs() < 1e-3, "the crate went {pushed}");
    assert!(walked < 0.6, "the character went {walked}");
    assert!(controllers.take_pushes().is_empty());
}

#[test]
fn a_character_with_a_push_force_pushes_a_low_crate_instead_of_stepping_onto_it() {
    let (pushed, _, mut controllers) = push_for_a_second(Some(1500.0), Vector3::new(1.0, 1.0, 1.0));
    assert!(pushed >= 2.0, "the crate went {pushed}");
    // The last step pushed it, along -Z.
    let pushes = controllers.take_pushes();
    assert!(
        pushes.iter().all(|(_, change)| change.z <= 0.0),
        "{pushes:?}"
    );
}
