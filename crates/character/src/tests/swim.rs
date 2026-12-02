//! Swimming (advanced physics AP1d): in, under, up, out, and the same
//! again from a rewind.

use super::*;

/// The swimming line in [`beach`]: the surface (4.5) less `SwimDepth`
/// (0.7) of the 2-unit body.
const LINE: f32 = 4.5 - 0.7 * 2.0;

/// A WaterVolume over `min`..`max`.
fn water_box(world: &mut World, min: Vector3, max: Vector3) -> InstanceId {
    let id = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    let size = Vector3::new(max.x - min.x, max.y - min.y, max.z - min.z);
    let middle = Vector3::new(
        (min.x + max.x) * 0.5,
        (min.y + max.y) * 0.5,
        (min.z + max.z) * 0.5,
    );
    world
        .set_property(id, "Size", Value::Vector3(size))
        .unwrap();
    world
        .set_property(id, "Position", Value::Vector3(middle))
        .unwrap();
    id
}

/// [`standing`]'s floor (top at 0) with a beach: a 20° slope rising to
/// land 5 high from z = 2 toward +Z, and the land from its top on. Water
/// 4.5 deep fills everything before z = 15, so the character, put on the
/// land at z = 20, walks forward (-Z) down the slope into it.
fn beach() -> (World, InstanceId, InstanceId) {
    let (mut world, controller, body) = standing();
    ramp(&mut world, 20.0);
    let top = 2.0 + 5.0 / 20.0_f32.to_radians().tan();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(80.0, 5.0, 30.0),
        Vector3::new(0.0, 2.5, top + 15.0),
    );
    water_box(
        &mut world,
        Vector3::new(-40.0, -1.0, -40.0),
        Vector3::new(40.0, 4.5, 15.0),
    );
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, 6.0, 20.0)),
        )
        .unwrap();
    (world, controller, body)
}

fn feet(world: &World, body: InstanceId) -> f32 {
    pos(world, body).y - 1.0
}

fn hold(jump: bool, crouch: bool) -> MoveInput {
    MoveInput {
        jump,
        crouch,
        ..MoveInput::default()
    }
}

/// Walked forward off the beach: swimming, floating at its line.
fn swimming_out(world: &mut World, controllers: &mut Controllers, controller: InstanceId) {
    run(world, controllers, forward(), 150);
    run(world, controllers, MoveInput::default(), 90);
    assert!(controllers.swimming(controller));
}

#[test]
fn a_character_walks_into_deep_water_and_swims_at_the_surface() {
    let (mut world, controller, body) = beach();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 10);
    assert!(!controllers.swimming(controller), "dry on the land");
    swimming_out(&mut world, &mut controllers, controller);
    let at = pos(&world, body);
    assert!(at.z < -5.0, "swam out past the slope: {at:?}");
    assert!(
        (feet(&world, body) - LINE).abs() < 0.05,
        "floats with the surface at its chest: feet {} line {LINE}",
        feet(&world, body)
    );
    assert_eq!(controllers.in_air(controller), None);
    assert!(controllers.take_landings().is_empty());
}

#[test]
fn crouch_dives_without_crouching_and_jump_surfaces() {
    let (mut world, controller, body) = beach();
    let mut controllers = Controllers::default();
    swimming_out(&mut world, &mut controllers, controller);
    run(&mut world, &mut controllers, hold(false, true), 90);
    assert!(controllers.swimming(controller));
    assert!(
        !controllers.crouched(controller),
        "a dive doesn't squash it"
    );
    let size = world
        .get(body)
        .unwrap()
        .property("Size")
        .unwrap()
        .as_vector3();
    assert_eq!(size, Some(Vector3::new(2.0, 2.0, 2.0)));
    // Down to the bottom (the floor's top is 0), and no further.
    let bottom = feet(&world, body);
    assert!(bottom.abs() < 0.1, "dived to the bottom: {bottom}");
    let assets = Assets::default();
    let mut frames = 0;
    while feet(&world, body) < LINE - 0.05 {
        controllers.step(&mut world, &assets, hold(true, false), FRAME);
        frames += 1;
        assert!(frames < 120, "Jump brings it back up");
        assert!(controllers.swimming(controller));
    }
    // About SwimVerticalSpeed (8) up: 3.1 units in under half a second
    // and a bit to get going.
    assert!(frames < 40, "{frames} frames to surface");
}

#[test]
fn jump_at_the_surface_leaps_out_and_it_falls_back_in_without_landing() {
    let (mut world, controller, body) = beach();
    let mut controllers = Controllers::default();
    swimming_out(&mut world, &mut controllers, controller);
    run(&mut world, &mut controllers, hold(true, false), 2);
    assert!(!controllers.swimming(controller), "leapt out");
    let mut highest = feet(&world, body);
    for _ in 0..30 {
        run(&mut world, &mut controllers, MoveInput::default(), 1);
        highest = highest.max(feet(&world, body));
    }
    // JumpHeight 7.2 from the line, as from the ground.
    assert!(highest > LINE + 6.5, "leapt {}", highest - LINE);
    run(&mut world, &mut controllers, MoveInput::default(), 120);
    assert!(controllers.swimming(controller), "back in the water");
    assert!((feet(&world, body) - LINE).abs() < 0.1);
    assert!(
        controllers.take_landings().is_empty(),
        "water isn't ground: no Landed, no fall damage"
    );
}

#[test]
fn a_swimmer_walks_out_up_the_bank() {
    let (mut world, controller, body) = beach();
    let mut controllers = Controllers::default();
    swimming_out(&mut world, &mut controllers, controller);
    run(&mut world, &mut controllers, back(), 240);
    let at = pos(&world, body);
    assert!(!controllers.swimming(controller), "out of the water");
    assert!(at.z > 16.0, "up on the land: {at:?}");
    assert!((feet(&world, body) - 5.0).abs() < 0.05);
    assert!(controllers.take_landings().is_empty());
}

#[test]
fn a_fall_into_deep_water_slows_and_never_lands() {
    let (mut world, controller, body) = standing();
    water_box(
        &mut world,
        Vector3::new(-40.0, 0.0, -40.0),
        Vector3::new(40.0, 10.0, 40.0),
    );
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, 40.0, 0.0)),
        )
        .unwrap();
    let mut controllers = Controllers::default();
    let mut deepest = f32::INFINITY;
    for _ in 0..240 {
        run(&mut world, &mut controllers, MoveInput::default(), 1);
        deepest = deepest.min(feet(&world, body));
    }
    assert!(deepest > 0.0, "slowed before the bottom: {deepest}");
    assert!(controllers.swimming(controller));
    assert!((feet(&world, body) - (10.0 - 1.4)).abs() < 0.05);
    assert!(controllers.take_landings().is_empty());
}

#[test]
fn water_that_isnt_swimmable_is_walked_through() {
    let (mut world, controller, body) = beach();
    let water = world.all_below(world.workspace(), |class| class == ClassName::WaterVolume)[0];
    world
        .set_property(water, "Swimmable", Value::Bool(false))
        .unwrap();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, forward(), 150);
    assert!(!controllers.swimming(controller));
    assert!(feet(&world, body).abs() < 0.05, "walked along the bottom");
}

#[test]
fn the_current_carries_a_swimmer() {
    let (mut world, controller, body) = beach();
    let water = world.all_below(world.workspace(), |class| class == ClassName::WaterVolume)[0];
    let mut controllers = Controllers::default();
    swimming_out(&mut world, &mut controllers, controller);
    world
        .set_property(
            water,
            "WaterCurrent",
            Value::Vector3(Vector3::new(3.0, 0.0, 0.0)),
        )
        .unwrap();
    let before = pos(&world, body);
    run(&mut world, &mut controllers, MoveInput::default(), 60);
    let after = pos(&world, body);
    assert!(
        (after.x - before.x - 3.0).abs() < 0.05,
        "{before:?} {after:?}"
    );
    assert!(controllers.swimming(controller));
}

#[test]
fn a_swimmers_steps_taken_again_from_its_state_end_the_same() {
    let (mut world, controller, body) = beach();
    let assets = Assets::default();
    let mut controllers = Controllers::default();
    swimming_out(&mut world, &mut controllers, controller);
    run(&mut world, &mut controllers, hold(false, true), 10);
    let start = controllers.state(&world, controller).unwrap();
    assert!(start.swimming);
    let drives: Vec<Drive> = [hold(false, true), hold(true, false), back(), forward()]
        .into_iter()
        .flat_map(|input| std::iter::repeat_n(input, 20))
        .map(|input| Drive {
            input,
            yaw: 0.0,
            seconds: FRAME,
            eyes: false,
        })
        .collect();
    for &drive in &drives {
        controllers.drive(&mut world, &assets, controller, drive);
    }
    let first = controllers.state(&world, controller).unwrap();
    let first_at = pos(&world, body);
    controllers.set_state(&mut world, &assets, controller, &start);
    assert!(controllers.swimming(controller));
    for &drive in &drives {
        controllers.drive_again(&mut world, &assets, controller, drive);
    }
    let again = controllers.state(&world, controller).unwrap();
    assert!(first.matches(&again), "{first:?} {again:?}");
    assert_eq!(first_at, pos(&world, body));
}
