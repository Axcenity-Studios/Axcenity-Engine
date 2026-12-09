//! A VR wearer's own steps and gaze (`wearer.rs`, VR play VR3).

use super::*;

fn wall(world: &mut World) {
    // Its near face is at z = -3.5.
    solid(
        world,
        PartType::Block,
        Vector3::new(6.0, 4.0, 1.0),
        Vector3::new(0.0, 1.0, -4.0),
    );
}

#[test]
fn a_wearers_steps_walk_the_body_and_a_wall_stops_it() {
    let assets = Assets::default();
    let (mut world, _, body) = standing();
    wall(&mut world);
    let mut controllers = Controllers::default();
    controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    let stood = controllers.standing(&world).unwrap();
    assert!(stood.grounded);
    assert_eq!(stood.feet, Vector3::new(0.0, 0.0, 0.0));
    assert_eq!(stood.height, 2.0);

    // A step to the side goes all the way.
    let went = controllers.walk_by(&mut world, &assets, 1.5, 0.0);
    assert_eq!(went, Some((1.5, 0.0)));
    assert_eq!(pos(&world, body), Vector3::new(1.5, 1.0, 0.0));

    // Ten units toward the wall stop at it: the body is 2 deep, so its
    // middle stays short of the wall's face.
    let (dx, dz) = controllers
        .walk_by(&mut world, &assets, 0.0, -10.0)
        .unwrap();
    let stopped = pos(&world, body);
    assert!(stopped.z < -1.0 && stopped.z > -3.2, "{stopped:?}");
    assert!((dx, dz) == (0.0, stopped.z), "{dx} {dz} {stopped:?}");
    // The step after leaves it standing there.
    controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    let stood = controllers.standing(&world).unwrap();
    assert!(stood.grounded);
    assert!((stood.feet.z - stopped.z).abs() < 1e-4);
}

#[test]
fn a_step_off_an_edge_falls_at_the_next_step() {
    let assets = Assets::default();
    let (mut world, _, body) = standing();
    let mut controllers = Controllers::default();
    controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    // The floor is 80 wide: 45 units along is past its edge.
    controllers.walk_by(&mut world, &assets, 45.0, 0.0).unwrap();
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    assert!(pos(&world, body).y < 0.0, "{:?}", pos(&world, body));
    assert!(!controllers.standing(&world).unwrap().grounded);
}

#[test]
fn the_keys_walk_the_way_the_wearer_looks() {
    let assets = Assets::default();
    let (mut world, controller, body) = standing();
    set(&mut world, controller, "WalkSpeed", 16.0);
    let mut controllers = Controllers::default();
    // Looking to the left of -Z is toward -X.
    controllers.look(&world, std::f32::consts::FRAC_PI_2, 0.0);
    controllers.step(&mut world, &assets, forward(), 0.25);
    let moved = pos(&world, body);
    assert!(
        (moved.x + 4.0).abs() < 1e-3 && moved.z.abs() < 1e-3,
        "{moved:?}"
    );
    // The camera looks that way too, in degrees.
    let view = controllers.view(&world).unwrap();
    assert!((view.orientation.y - 90.0).abs() < 1e-3, "{view:?}");
}

#[test]
fn a_body_scripts_hold_isnt_walked() {
    let assets = Assets::default();
    let (mut world, controller, body) = standing();
    let mut controllers = Controllers::default();
    controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    set_movement(&mut world, controller, "Flying");
    assert_eq!(controllers.walk_by(&mut world, &assets, 1.0, 0.0), None);
    assert_eq!(pos(&world, body), Vector3::new(0.0, 1.0, 0.0));
    // No character at all: nothing stands, nothing walks.
    let mut empty = World::new();
    assert_eq!(controllers.standing(&empty), None);
    assert_eq!(controllers.walk_by(&mut empty, &assets, 1.0, 0.0), None);
}

/// How fast a pointed arc drops in these tests, units a second squared.
const DROP: f32 = 20.0;

#[test]
fn a_pointed_arc_lands_on_the_floor_within_reach() {
    let assets = Assets::default();
    let (mut world, _, _) = standing();
    let mut controllers = Controllers::default();
    controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    // From a hand at shoulder height, thrown along +X and a little up:
    // 4 + 2t - 10t² is 0 at t = 0.74, 7.4 units along.
    let origin = Vector3::new(0.0, 4.0, 0.0);
    let velocity = Vector3::new(10.0, 2.0, 0.0);
    let landing = controllers
        .arc_landing(&world, &assets, origin, velocity, DROP, 20.0)
        .unwrap();
    assert!(landing.open, "{landing:?}");
    let point = landing.point;
    assert!(
        (point.x - 7.4).abs() < 0.3 && point.y.abs() < 1e-3 && point.z == 0.0,
        "{point:?}"
    );
    // The path leaves the hand, rises first, and ends where it lands.
    assert_eq!(landing.path[0], origin);
    assert!(landing.path[1].y > origin.y);
    assert_eq!(*landing.path.last().unwrap(), point);
    assert!(landing.path.len() > 10);

    // The same spot is out of a shorter reach.
    let short = controllers
        .arc_landing(&world, &assets, origin, velocity, DROP, 5.0)
        .unwrap();
    assert_eq!(short.point, point);
    assert!(!short.open);
    // An arc thrown at the sky meets nothing.
    let up = Vector3::new(0.0, 60.0, 0.0);
    let sky = controllers
        .arc_landing(&world, &assets, origin, up, 0.0, 20.0)
        .unwrap();
    assert!(!sky.open && sky.point.y > 100.0, "{sky:?}");
}

#[test]
fn nobody_lands_on_a_wall_beside_one_under_a_low_ceiling_or_on_a_steep_slope() {
    let assets = Assets::default();
    let (mut world, _, _) = standing();
    wall(&mut world);
    let mut controllers = Controllers::default();
    controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    let land = |world: &World, origin: Vector3, velocity: Vector3| {
        controllers
            .arc_landing(world, &assets, origin, velocity, DROP, 50.0)
            .unwrap()
    };
    let down = Vector3::new(0.0, -10.0, 0.0);
    // Straight at the wall's face.
    let face = land(
        &world,
        Vector3::new(0.0, 2.0, 0.0),
        Vector3::new(0.0, 0.0, -30.0),
    );
    assert!((face.point.z + 3.5).abs() < 1e-3, "{face:?}");
    assert!(!face.open);
    // The floor half a unit from the wall: the body is 2 across.
    let beside = land(&world, Vector3::new(0.0, 2.0, -3.0), down);
    assert!(beside.point.y.abs() < 1e-3 && !beside.open, "{beside:?}");
    // Clear of it there is room.
    let clear = land(&world, Vector3::new(0.0, 2.0, -2.0), down);
    assert!(clear.open, "{clear:?}");
    // The wall's top is ground like any other.
    let top = land(&world, Vector3::new(0.0, 5.0, -4.0), down);
    assert!((top.point.y - 3.0).abs() < 1e-3 && top.open, "{top:?}");

    // Under a ceiling lower than the body is tall (2), pointed at from
    // the side.
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(6.0, 0.5, 6.0),
        Vector3::new(20.0, 1.75, 0.0),
    );
    let under = land(
        &world,
        Vector3::new(14.0, 1.0, 0.0),
        Vector3::new(30.0, 0.0, 0.0),
    );
    assert!(
        under.point.y.abs() < 1e-3 && under.point.x > 17.0 && !under.open,
        "{under:?}"
    );

    // A slope steeper than MaxSlopeAngle (45 degrees).
    let slope = solid(
        &mut world,
        PartType::Block,
        Vector3::new(12.0, 1.0, 6.0),
        Vector3::new(-20.0, 1.0, 0.0),
    );
    world
        .set_property(
            slope,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 0.0, 60.0)),
        )
        .unwrap();
    let steep = land(&world, Vector3::new(-20.0, 12.0, 0.0), down);
    assert!(steep.point.y > 0.5 && !steep.open, "{steep:?}");
}

#[test]
fn a_teleport_stands_the_body_where_it_landed_at_rest() {
    let assets = Assets::default();
    let (mut world, controller, body) = standing();
    let mut controllers = Controllers::default();
    controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    // Mid-jump, so it's moving up.
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, jump, 4);
    assert!(pos(&world, body).y > 1.05);
    assert!(controllers.stand_at(&mut world, Vector3::new(12.0, 0.0, -6.0)));
    let placed = pos(&world, body);
    assert!(
        placed.x == 12.0 && placed.z == -6.0 && (placed.y - 1.0).abs() < 0.1,
        "{placed:?}"
    );
    run(&mut world, &mut controllers, MoveInput::default(), 3);
    let stood = controllers.standing(&world).unwrap();
    assert!(stood.grounded, "{stood:?}");
    assert!(
        (stood.feet.x - 12.0).abs() < 1e-4 && stood.feet.y.abs() < 1e-3,
        "{stood:?}"
    );

    // A body scripts hold stays where it is, and points nowhere.
    set_movement(&mut world, controller, "Flying");
    assert!(!controllers.stand_at(&mut world, Vector3::new(0.0, 0.0, 0.0)));
    assert_eq!(pos(&world, body).x, 12.0);
    let held = controllers.arc_landing(
        &world,
        &assets,
        Vector3::new(12.0, 4.0, -6.0),
        Vector3::new(10.0, 0.0, 0.0),
        DROP,
        20.0,
    );
    assert_eq!(held, None);
}

#[test]
fn a_head_through_a_wall_is_known_and_one_over_a_table_isnt() {
    let assets = Assets::default();
    let (mut world, _, _) = standing();
    wall(&mut world);
    // A table to the side, lower than the head: its top is at y = 1.2.
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(3.0, 1.2, 3.0),
        Vector3::new(3.0, 0.6, 0.0),
    );
    let mut controllers = Controllers::default();
    controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    let past = |head: Vector3| controllers.head_past(&world, &assets, head, 0.3);
    // Over the body, and leaning out over the table: nothing in the way.
    assert_eq!(past(Vector3::new(0.0, 1.9, 0.0)), 0.0);
    assert_eq!(past(Vector3::new(2.5, 1.9, 0.0)), 0.0);
    // Close to the wall (its face is at z = -3.5) the margin reaches it.
    let near = past(Vector3::new(0.0, 1.9, -3.4));
    assert!((near - 0.2).abs() < 1e-3, "{near}");
    // Through it, by as far as the head has gone in, and out the far side.
    let inside = past(Vector3::new(0.0, 1.9, -4.0));
    assert!((inside - 0.8).abs() < 1e-3, "{inside}");
    assert!(past(Vector3::new(0.0, 1.9, -6.0)) > 2.0);
    // No character, no wall to be through.
    assert_eq!(
        Controllers::default().head_past(&World::new(), &assets, Vector3::new(0.0, 1.0, 0.0), 0.3),
        0.0
    );
}
