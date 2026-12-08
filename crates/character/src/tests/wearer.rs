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
