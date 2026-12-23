//! Weathering stage 5: the abandoned-house sample. Its floor plan is
//! breakable and weathered, and the blast its script sets off in front of
//! the house breaks the front door and glass, which stay broken, while the
//! walls stand.

use axcenity_core::breakable::{BROKEN_PIECES, broken_pieces};
use axcenity_core::{ClassName, Value};

use super::tests::start_example_in;
use super::*;

const FRAME: f64 = 1.0 / 60.0;

#[test]
fn the_blast_breaks_the_front_door_and_glass_of_the_abandoned_house_and_they_stay_broken() {
    let (mut world, mut scripts, folder) = start_example_in("abandoned-house");
    let assets = Assets::new(&folder);
    scripts.set_assets(assets.clone());
    let mut physics = Physics::with_assets(assets);
    let run = |world: &mut World,
               scripts: &mut ScriptRuntime,
               physics: &mut Physics,
               from: f64,
               to: f64| {
        let mut clock = from;
        while clock < to {
            scripts.step(world, FRAME);
            scripts.apply_shatters(world, physics);
            physics.step(world, FRAME);
            let touches = physics.take_touches();
            scripts.fire_touched(world, &touches);
            scripts.fire_breaks(world, physics);
            scripts.heartbeat(world, FRAME);
            for line in scripts.take_output() {
                assert!(line.kind != OutputKind::Error, "{}", line.text);
            }
            clock += FRAME;
        }
    };
    let house = world.find_first_child(world.workspace(), "House").unwrap();
    let opening = |world: &World, name: &str| world.find_first_child(house, name).unwrap();
    let fractures_in = |world: &World, item| {
        world
            .descendants(item)
            .into_iter()
            .filter(|&id| world.get(id).unwrap().class() == ClassName::Fracture)
            .count()
    };
    run(&mut world, &mut scripts, &mut physics, 0.0, 1.0);
    // Before the blast: the plan made its breakable pieces, under an old
    // Weathering.
    let door = opening(&world, "FrontDoor");
    assert!(fractures_in(&world, door) > 0, "the front door can break");
    assert!(fractures_in(&world, opening(&world, "FrontWindow")) > 0);
    let weathering = axcenity_core::weathering::governing(&world, door).unwrap();
    assert_eq!(world.get(weathering).unwrap().parent(), Some(house));
    let walls = |world: &World| {
        world
            .descendants(house)
            .into_iter()
            .filter(|&id| world.get(id).unwrap().name() == "Wall")
            .count()
    };
    let walls_before = walls(&world);
    assert!(walls_before > 0);

    // The blast goes off at 4 s.
    run(&mut world, &mut scripts, &mut physics, 1.0, 6.0);
    let broken = broken_pieces(world.get(door).unwrap());
    assert!(
        broken.iter().any(|key| key.starts_with("Leaf")),
        "the door came off: {broken:?}"
    );
    let window = opening(&world, "FrontWindow");
    let glass = broken_pieces(world.get(window).unwrap());
    assert!(
        glass.iter().any(|key| key.starts_with("Glass")),
        "the window broke: {glass:?}"
    );
    // The pieces lie in the plan, beside what made them.
    let pieces = world
        .get(house)
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| world.get(id).unwrap().class() == ClassName::Model)
        .count();
    assert!(pieces > 0, "the pieces are in the house");
    assert_eq!(walls(&world), walls_before, "the walls stand");

    // Made again (as any change to the plan does), it doesn't come back.
    world
        .set_property(door, "Offset", Value::Number(6.01))
        .unwrap();
    run(&mut world, &mut scripts, &mut physics, 6.0, 6.5);
    let door_parts = world
        .get(door)
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| world.get(id).unwrap().name() == "Leaf")
        .count();
    assert!(world.get(door).unwrap().attribute(BROKEN_PIECES).is_some());
    assert_eq!(door_parts, 0, "the broken leaf isn't made again");
}
