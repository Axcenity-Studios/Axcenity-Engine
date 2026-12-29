//! Wall jumps and sliding down steep slopes (advanced physics AP2d,
//! part 3): `WallJump` and `SlopeSlide`, both off by default; and
//! sliding along the ground from a run (`RunSlide`, 2026-12-29), off by
//! default too.

use super::*;

fn feet(world: &World, body: InstanceId) -> f32 {
    pos(world, body).y - 1.0
}

fn jump() -> MoveInput {
    MoveInput {
        jump: true,
        ..MoveInput::default()
    }
}

fn on(world: &mut World, controller: InstanceId, name: &str) {
    world
        .set_property(controller, name, Value::Bool(true))
        .unwrap();
}

#[test]
fn wall_jumps_and_slope_slides_are_off_by_default() {
    let (world, controller, _) = standing();
    let instance = world.get(controller).unwrap();
    for name in ["WallJump", "SlopeSlide"] {
        assert_eq!(
            instance.property(name).and_then(Value::as_bool),
            Some(false),
            "{name}"
        );
    }
}

/// [`standing`] with a wall 20 wide and 30 high whose face is 0.2 in
/// front of the body (at z = -1.2).
fn by_a_wall() -> (World, InstanceId, InstanceId) {
    let (mut world, controller, body) = standing();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 30.0, 2.0),
        Vector3::new(0.0, 15.0, -2.2),
    );
    (world, controller, body)
}

/// Jumps, and presses Jump again 10 frames later, as it still rises:
/// where the character is then, and its highest feet and fastest step
/// across the ground over the next 30 frames.
fn jump_twice(
    world: &mut World,
    controllers: &mut Controllers,
    body: InstanceId,
) -> (Vector3, f32, f32) {
    run(world, controllers, MoveInput::default(), 5);
    run(world, controllers, jump(), 1);
    run(world, controllers, MoveInput::default(), 9);
    let at = pos(world, body);
    run(world, controllers, jump(), 1);
    let (mut highest, mut fastest) = (feet(world, body), 0.0_f32);
    let mut last = pos(world, body);
    for _ in 0..30 {
        run(world, controllers, MoveInput::default(), 1);
        let now = pos(world, body);
        highest = highest.max(now.y - 1.0);
        fastest = fastest.max((now.x - last.x).hypot(now.z - last.z));
        last = now;
    }
    (at, highest, fastest)
}

#[test]
fn jump_in_the_air_by_a_wall_leaps_up_and_away_with_wall_jump_on_only() {
    // Off: the second press does nothing, and a jump peaks at JumpHeight.
    let (mut world, _, body) = by_a_wall();
    let mut controllers = Controllers::default();
    let (at, highest, _) = jump_twice(&mut world, &mut controllers, body);
    assert!(highest < 7.2 + 0.05, "{highest}");
    assert!((pos(&world, body).z - at.z).abs() < 1e-3);

    // On: it launches again from where it was, away from the wall, never
    // faster across the ground than it walks.
    let (mut world, controller, body) = by_a_wall();
    on(&mut world, controller, "WallJump");
    let mut controllers = Controllers::default();
    let (at, highest, fastest) = jump_twice(&mut world, &mut controllers, body);
    assert!(at.y - 1.0 > 4.0, "it was still rising: {at:?}");
    assert!(highest > at.y - 1.0 + 7.0, "{highest} from {at:?}");
    assert!(pos(&world, body).z > at.z + 1.5, "{:?}", pos(&world, body));
    assert!(fastest <= 16.0 * FRAME + 1e-4, "{fastest}");
    // And it lands, once.
    run(&mut world, &mut controllers, MoveInput::default(), 120);
    assert!(feet(&world, body).abs() < 1e-3);
    assert_eq!(controllers.take_landings().len(), 1);
}

#[test]
fn jump_in_the_air_away_from_walls_does_nothing_with_wall_jump_on() {
    let (mut world, controller, body) = standing();
    on(&mut world, controller, "WallJump");
    let mut controllers = Controllers::default();
    let (at, highest, _) = jump_twice(&mut world, &mut controllers, body);
    assert!(highest < 7.2 + 0.05, "{highest}");
    assert!((pos(&world, body).z - at.z).abs() < 1e-3);
}

/// A slope 50 degrees steep (over `MaxSlopeAngle`'s 45), 20 high and 40
/// wide, whose foot is at z = 2 and `lift` above the floor, rising toward
/// +Z, and the character just over it with its middle at z = 12.
fn on_a_steep_slope(lift: f32) -> (World, InstanceId, InstanceId) {
    let (mut world, controller, body) = standing();
    let length = 20.0 / 50f32.to_radians().tan();
    solid(
        &mut world,
        PartType::Wedge,
        Vector3::new(40.0, 20.0, length),
        Vector3::new(0.0, lift + 10.0, 2.0 + length * 0.5),
    );
    let under = lift + 10.0 * 50f32.to_radians().tan();
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, under + 1.05, 12.0)),
        )
        .unwrap();
    (world, controller, body)
}

#[test]
fn off_by_default_a_character_stands_still_on_a_steep_slope() {
    let (mut world, _, body) = on_a_steep_slope(0.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    let at = pos(&world, body);
    run(&mut world, &mut controllers, MoveInput::default(), 60);
    assert_eq!(pos(&world, body), at);
    assert!(at.y > 10.0, "{at:?}");
}

#[test]
fn slope_slide_slides_down_no_faster_than_a_walk_and_stops_on_the_flat() {
    let (mut world, controller, body) = on_a_steep_slope(0.0);
    on(&mut world, controller, "SlopeSlide");
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 3);
    assert!(controllers.sliding(controller));
    let mut last = pos(&world, body);
    let mut fastest = 0.0_f32;
    for _ in 0..120 {
        run(&mut world, &mut controllers, MoveInput::default(), 1);
        let now = pos(&world, body);
        // Down the slope, toward -Z, never up it.
        assert!(now.z <= last.z + 1e-4, "{now:?} after {last:?}");
        fastest = fastest.max((now.x - last.x).hypot(now.z - last.z));
        last = now;
    }
    assert!(fastest <= 16.0 * FRAME + 1e-4, "{fastest}");
    assert!(fastest > 15.0 * FRAME, "it reached its walk: {fastest}");
    // On the floor past its foot, standing, no fall landed.
    assert!(!controllers.sliding(controller));
    assert!(feet(&world, body).abs() < 1e-3, "{}", feet(&world, body));
    assert!(pos(&world, body).z < 2.0, "{:?}", pos(&world, body));
    assert!(controllers.in_air(controller).is_none());
    let at = pos(&world, body);
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    assert_eq!(pos(&world, body), at);
}

#[test]
fn a_slide_steers_across_the_slope_but_never_up_it() {
    let (mut world, controller, body) = on_a_steep_slope(0.0);
    on(&mut world, controller, "SlopeSlide");
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 3);
    let start = pos(&world, body);
    let up_and_left = MoveInput {
        back: true,
        left: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, up_and_left, 20);
    let now = pos(&world, body);
    assert!(controllers.sliding(controller));
    assert!(now.z < start.z, "{now:?} from {start:?}");
    assert!(now.x < start.x - 1.0, "{now:?} from {start:?}");
}

#[test]
fn a_slide_off_a_slopes_edge_falls_and_lands() {
    // The slope's foot is 6 over the floor, with nothing under it.
    let (mut world, controller, body) = on_a_steep_slope(6.0);
    on(&mut world, controller, "SlopeSlide");
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 3);
    controllers.take_landings();
    assert!(controllers.sliding(controller));
    run(&mut world, &mut controllers, MoveInput::default(), 180);
    assert!(!controllers.sliding(controller));
    assert!(feet(&world, body).abs() < 1e-3, "{}", feet(&world, body));
    assert!(pos(&world, body).z < 2.0, "{:?}", pos(&world, body));
    assert_eq!(controllers.take_landings().len(), 1);
}

/// Steps `inputs` 15 frames each from `controllers`' state, then again
/// from the same state: both ends' states and where the body was.
fn twice(
    world: &mut World,
    controllers: &mut Controllers,
    controller: InstanceId,
    body: InstanceId,
    inputs: &[MoveInput],
) -> [(CharacterState, Vector3); 2] {
    let assets = Assets::default();
    let start = controllers.state(world, controller).unwrap();
    let drives: Vec<Drive> = inputs
        .iter()
        .flat_map(|&input| std::iter::repeat_n(input, 15))
        .map(|input| Drive {
            input,
            yaw: 0.0,
            seconds: FRAME,
            eyes: false,
        })
        .collect();
    for &drive in &drives {
        controllers.drive(world, &assets, controller, drive);
    }
    let first = (
        controllers.state(world, controller).unwrap(),
        pos(world, body),
    );
    controllers.set_state(world, &assets, controller, &start);
    for &drive in &drives {
        controllers.drive_again(world, &assets, controller, drive);
    }
    [
        first,
        (
            controllers.state(world, controller).unwrap(),
            pos(world, body),
        ),
    ]
}

/// [`twice`], checking both end the same.
fn again_ends_the_same(
    world: &mut World,
    controllers: &mut Controllers,
    controller: InstanceId,
    body: InstanceId,
    inputs: &[MoveInput],
) {
    let [(first, first_at), (again, at)] = twice(world, controllers, controller, body, inputs);
    assert!(first.matches(&again), "{first:?} {again:?}");
    assert_eq!(first_at, at);
}

/// [`again_ends_the_same`], but where the body may end a rounding away
/// (putting a state back moves the body by the difference, which can
/// land a last bit off where it started).
fn again_ends_within_rounding(
    world: &mut World,
    controllers: &mut Controllers,
    controller: InstanceId,
    body: InstanceId,
    inputs: &[MoveInput],
) {
    let [(first, first_at), (again, at)] = twice(world, controllers, controller, body, inputs);
    assert!(first.matches(&again), "{first:?} {again:?}");
    let gap = (at.x - first_at.x).abs() + (at.y - first_at.y).abs() + (at.z - first_at.z).abs();
    assert!(gap < 1e-4, "{first_at:?} {at:?}");
}

#[test]
fn wall_jumps_and_slides_taken_again_from_their_state_end_the_same() {
    // Mid-kick from a wall jump.
    let (mut world, controller, body) = by_a_wall();
    on(&mut world, controller, "WallJump");
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    run(&mut world, &mut controllers, jump(), 1);
    run(&mut world, &mut controllers, MoveInput::default(), 9);
    run(&mut world, &mut controllers, jump(), 1);
    run(&mut world, &mut controllers, MoveInput::default(), 3);
    let kick = controllers.state(&world, controller).unwrap().climb.kick;
    assert!(kick[1] > 1.0, "{kick:?}");
    again_ends_the_same(
        &mut world,
        &mut controllers,
        controller,
        body,
        &[forward(), MoveInput::default(), jump(), forward()],
    );

    // Mid-slide.
    let (mut world, controller, body) = on_a_steep_slope(0.0);
    on(&mut world, controller, "SlopeSlide");
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 3);
    assert!(
        controllers
            .state(&world, controller)
            .unwrap()
            .climb
            .slide
            .is_some()
    );
    let left = MoveInput {
        left: true,
        ..MoveInput::default()
    };
    again_ends_the_same(
        &mut world,
        &mut controllers,
        controller,
        body,
        &[MoveInput::default(), left, back(), MoveInput::default()],
    );
}

#[test]
fn a_character_nobody_moves_slides_off_a_steep_slope_it_was_put_on() {
    // The first character takes the (empty) input; a second one beside it
    // on the slope has no input and no MoveDirection.
    let (mut world, _, _) = on_a_steep_slope(0.0);
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let body = world.create(ClassName::Part).unwrap();
    world.set_parent(body, Some(model)).unwrap();
    let under = 10.0 * 50f32.to_radians().tan();
    for (name, value) in [
        ("Size", Vector3::new(2.0, 2.0, 2.0)),
        ("Position", Vector3::new(8.0, under + 1.05, 12.0)),
    ] {
        world
            .set_property(body, name, Value::Vector3(value))
            .unwrap();
    }
    let npc = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(npc, Some(model)).unwrap();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    // Off, it isn't even stepped: it hangs where it was put.
    assert!(feet(&world, body) > 8.0, "{:?}", pos(&world, body));
    on(&mut world, npc, "SlopeSlide");
    run(&mut world, &mut controllers, MoveInput::default(), 120);
    assert!(feet(&world, body).abs() < 1e-3, "{:?}", pos(&world, body));
}

/// [`standing`] with `RunSlide` on, walking at 8 and running at 20, having
/// run 20 frames toward -Z.
fn running_with_run_slide() -> (World, InstanceId, InstanceId, Controllers) {
    let (mut world, controller, body) = standing();
    on(&mut world, controller, "RunSlide");
    set(&mut world, controller, "WalkSpeed", 8.0);
    set(&mut world, controller, "RunSpeed", 20.0);
    set(&mut world, controller, "CrouchHeight", 1.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 2);
    run(&mut world, &mut controllers, running(), 20);
    (world, controller, body, controllers)
}

fn running() -> MoveInput {
    MoveInput {
        run: true,
        ..forward()
    }
}

fn sliding() -> MoveInput {
    MoveInput {
        crouch: true,
        ..running()
    }
}

#[test]
fn crouch_at_a_run_only_crouches_with_run_slide_off() {
    let (mut world, controller, body) = standing();
    let instance = world.get(controller).unwrap();
    assert_eq!(
        instance.property("RunSlide").and_then(Value::as_bool),
        Some(false)
    );
    set(&mut world, controller, "WalkSpeed", 8.0);
    set(&mut world, controller, "RunSpeed", 20.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, running(), 20);
    let from = pos(&world, body).z;
    run(&mut world, &mut controllers, sliding(), 30);
    assert!(!controllers.run_sliding(controller));
    // Half a second of a crouched run: 10 a second.
    let went = from - pos(&world, body).z;
    assert!((went - 5.0).abs() < 0.2, "{went}");
    assert_ne!(
        controllers.movement(controller).unwrap().kind,
        axcenity_core::locomotion::MoveKind::Slide
    );
}

#[test]
fn crouch_at_a_run_slides_low_slowing_by_its_friction_and_ends_crouched() {
    let (mut world, controller, body, mut controllers) = running_with_run_slide();
    let from = pos(&world, body).z;
    run(&mut world, &mut controllers, sliding(), 1);
    assert!(controllers.run_sliding(controller));
    assert_eq!(size(&world, body).y, 1.0, "low");
    assert_eq!(
        controllers.movement(controller).unwrap().kind,
        axcenity_core::locomotion::MoveKind::Slide
    );
    // From 20 a second, slowing by 14 a second each second, it ends at the
    // crouched walk's 4: (20 - 4) / 14 = 1.14 seconds, (20² - 4²) / 28 =
    // 13.7 units along.
    let mut frames = 1;
    while controllers.run_sliding(controller) && frames < 200 {
        run(&mut world, &mut controllers, sliding(), 1);
        frames += 1;
    }
    let seconds = frames as f32 * FRAME;
    assert!((seconds - 1.14).abs() < 0.05, "{seconds} s");
    let went = from - pos(&world, body).z;
    assert!((went - 13.7).abs() < 0.5, "{went}");
    assert!(pos(&world, body).x.abs() < 1e-3);
    // Crouch still held: it goes on crouched, at the crouched run's 10.
    assert_eq!(size(&world, body).y, 1.0);
    let at = pos(&world, body).z;
    run(&mut world, &mut controllers, sliding(), 30);
    assert!((at - pos(&world, body).z - 5.0).abs() < 0.2);
}

#[test]
fn a_slide_goes_on_when_crouch_is_let_go_and_stands_after() {
    let (mut world, controller, body, mut controllers) = running_with_run_slide();
    run(&mut world, &mut controllers, sliding(), 1);
    run(&mut world, &mut controllers, running(), 30);
    assert!(controllers.run_sliding(controller), "still sliding");
    assert_eq!(size(&world, body).y, 1.0);
    run(&mut world, &mut controllers, running(), 60);
    assert!(!controllers.run_sliding(controller));
    assert_eq!(size(&world, body).y, 2.0, "stood up");
}

#[test]
fn the_keys_steer_a_slide_only_a_little() {
    let (mut world, controller, body, mut controllers) = running_with_run_slide();
    let from = pos(&world, body);
    let right = MoveInput {
        right: true,
        crouch: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, sliding(), 1);
    run(&mut world, &mut controllers, right, 30);
    assert!(controllers.run_sliding(controller));
    let at = pos(&world, body);
    // Half a second turning at most STEER a second toward +X: still mostly
    // ahead.
    assert!(at.x > from.x + 0.3, "{at:?}");
    assert!(from.z - at.z > 2.0 * (at.x - from.x), "{from:?} {at:?}");
}

#[test]
fn a_wall_or_a_jump_ends_a_slide() {
    let (mut world, controller, body, mut controllers) = running_with_run_slide();
    // A wall across the way, its face 3 ahead.
    let z = pos(&world, body).z;
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 30.0, 2.0),
        Vector3::new(0.0, 15.0, z - 5.0),
    );
    run(&mut world, &mut controllers, sliding(), 30);
    assert!(!controllers.run_sliding(controller), "stopped by the wall");
    assert!(pos(&world, body).z > z - 4.1, "{:?}", pos(&world, body));

    let (mut world, controller, body, mut controllers) = running_with_run_slide();
    run(&mut world, &mut controllers, sliding(), 10);
    assert!(controllers.run_sliding(controller));
    let jumping = MoveInput {
        jump: true,
        ..running()
    };
    run(&mut world, &mut controllers, jumping, 1);
    assert!(!controllers.run_sliding(controller));
    run(&mut world, &mut controllers, running(), 5);
    assert!(feet(&world, body) > 0.5, "jumped: {}", feet(&world, body));
}

#[test]
fn a_slide_from_a_run_taken_again_from_its_state_ends_the_same() {
    let (mut world, controller, body, mut controllers) = running_with_run_slide();
    run(&mut world, &mut controllers, sliding(), 3);
    assert!(
        controllers
            .state(&world, controller)
            .unwrap()
            .climb
            .run_slide
            .is_some()
    );
    let left = MoveInput {
        left: true,
        crouch: true,
        ..MoveInput::default()
    };
    again_ends_within_rounding(
        &mut world,
        &mut controllers,
        controller,
        body,
        // Still sliding, low, at the end.
        &[sliding(), left, running()],
    );
}
