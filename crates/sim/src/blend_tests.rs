//! Roadmap G3: which moving parts hosts draw between physics steps.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Sim;

fn part(world: &mut World, position: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(position))
        .unwrap();
    id
}

fn weld(world: &mut World, part0: InstanceId, part1: InstanceId) {
    let weld = world.create(ClassName::WeldConstraint).unwrap();
    world.set_parent(weld, Some(part0)).unwrap();
    world
        .set_property(weld, "Part0", Value::Instance(Some(part0)))
        .unwrap();
    world
        .set_property(weld, "Part1", Value::Instance(Some(part1)))
        .unwrap();
}

#[test]
fn the_car_the_player_sits_in_blends_and_the_camera_moves_with_it() {
    let mut world = World::new();
    // The player's character welded onto a falling cart, as a seat welds
    // it, and a crate falling beside them.
    let cart = part(&mut world, Vector3::new(0.0, 50.0, 0.0));
    let character =
        axcenity_character::rig::character(&mut world, Vector3::new(0.0, 50.5, 0.0), "");
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    let torso = world.find_first_child(character, "Torso").unwrap();
    weld(&mut world, cart, torso);
    let crate_ = part(&mut world, Vector3::new(20.0, 50.0, 0.0));

    let mut sim = Sim::new(world, crate::script_runtime(), Assets::default());
    // The controller steps first each frame, which is how the frame knows
    // whose character it is.
    let assets = sim.assets.clone();
    sim.characters
        .step(&mut sim.world, &assets, Default::default(), 0.0);
    for _ in 0..10 {
        sim.physics.step(&mut sim.world, 1.0 / 60.0);
    }
    // A frame that leaves a third of a step to go.
    sim.physics.step(&mut sim.world, 1.0 / 60.0 + 1.0 / 180.0);
    // Everything is drawn between steps, the car and its driver too
    // (until 2026-12-20 they were drawn stepped, and the world went past
    // a driver in 60 Hz jumps).
    let drawn: Vec<InstanceId> = sim.blends().iter().map(|b| b.part).collect();
    for id in [cart, torso, crate_] {
        assert!(drawn.contains(&id), "{drawn:?}");
    }
    // The camera on the character moves by as much as the character is
    // drawn from where it fell to: a falling cart is drawn a little above.
    let offset = sim.camera_draw_offset();
    let blend = sim.blends().into_iter().find(|b| b.part == torso).unwrap();
    let alpha = sim.physics.blend_alpha();
    assert!(alpha > 0.2 && alpha < 0.45, "{alpha}");
    let expected = (blend.from_position.y - blend.to_position.y) * (1.0 - alpha);
    assert!(offset.y > 0.0, "{offset:?}");
    assert!(
        (offset.y - expected).abs() < 1e-3,
        "{offset:?} vs {expected}"
    );
    assert!(offset.x.abs() < 1e-4 && offset.z.abs() < 1e-4);
}

#[test]
fn a_camera_on_nothing_moving_takes_no_offset() {
    let mut world = World::new();
    let crate_ = part(&mut world, Vector3::new(20.0, 50.0, 0.0));
    let mut sim = Sim::new(world, crate::script_runtime(), Assets::default());
    for _ in 0..5 {
        sim.physics.step(&mut sim.world, 1.0 / 50.0);
    }
    assert!(sim.blends().iter().any(|b| b.part == crate_));
    // No character and the fly camera: nothing is followed.
    assert_eq!(sim.camera_draw_offset(), Vector3::default());
}
