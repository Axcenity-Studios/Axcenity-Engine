//! Floor plan doors that open (architecture plan, phase A): a door's
//! `IsOpen` moves its parts in place, over [`DOOR_SECONDS`], without
//! making the plan again; hinged, sliding and roll-up doors; the
//! threshold; the prompt and what it says.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::floor_plan_tests::{assets, floor_plan, opening, square, v3_of};
use crate::{DOOR_PROMPT, DOOR_SECONDS, Generators};

/// A square house 20 across with a 4-wide door 10 along its first wall
/// (at z 0, the house on its +z side), made by `generators`.
fn house(generators: &mut Generators, properties: &[(&str, Value)]) -> (World, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [
        ("Sill", Value::Number(0.0)),
        ("Height", Value::Number(7.5)),
        ("Offset", Value::Number(10.0)),
    ]
    .iter()
    .chain(properties)
    {
        world.set_property(door, name, value.clone()).unwrap();
    }
    assert!(generators.update(&mut world, &assets()).is_empty());
    (world, door)
}

fn operation(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanDoorOperation".to_owned(),
        item: name.to_owned(),
    })
}

/// Where each of `door`'s parts named `name` is.
fn at(world: &World, door: InstanceId, name: &str) -> Vec<(Vec3, Vec3)> {
    world
        .get(door)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap())
        .filter(|part| part.name() == name)
        .map(|part| (v3_of(part, "Position"), v3_of(part, "Size")))
        .collect()
}

/// The middle of `door`'s leaf: of its stiles and rails, named Leaf.
fn leaf_middle(world: &World, door: InstanceId) -> Vec3 {
    let pieces = at(world, door, "Leaf");
    pieces.iter().map(|(p, _)| *p).sum::<Vec3>() / pieces.len() as f32
}

/// Opens (or shuts) `door` and steps `seconds`, a frame at a time.
fn run(generators: &mut Generators, world: &mut World, seconds: f64) {
    let frames = (seconds * 60.0).round() as usize;
    for _ in 0..frames {
        assert!(generators.update(world, &assets()).is_empty());
        generators.swing_doors(world, 1.0 / 60.0);
    }
}

#[test]
fn opening_a_door_swings_its_leaf_in_place_over_a_second_without_making_it_again() {
    let mut generators = Generators::default();
    let (mut world, door) = house(&mut generators, &[]);
    let parts = world.get(door).unwrap().children().to_vec();
    let shut = leaf_middle(&world, door);
    // Shut: across the doorway, against the inside face.
    assert!((shut.z - 0.4).abs() < 1e-3, "{shut:?}");

    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, DOOR_SECONDS / 2.0);
    let half = leaf_middle(&world, door);
    assert!(half.z > shut.z + 0.5, "partway round: {half:?}");
    run(&mut generators, &mut world, DOOR_SECONDS);
    let open = leaf_middle(&world, door);
    // Swung 90° into the house on its left hinge (+x looking in).
    assert!(open.z > 1.5 && open.x > 11.0, "{open:?}");
    assert_eq!(
        world.get(door).unwrap().children(),
        parts.as_slice(),
        "the same parts moved; nothing was made again"
    );

    world
        .set_property(door, "IsOpen", Value::Bool(false))
        .unwrap();
    run(&mut generators, &mut world, DOOR_SECONDS + 0.1);
    let again = leaf_middle(&world, door);
    assert!((again - shut).length() < 1e-3, "{again:?} {shut:?}");
}

#[test]
fn swing_angle_sets_how_far_a_hinged_door_opens() {
    let mut generators = Generators::default();
    let (mut world, door) = house(
        &mut generators,
        &[
            ("IsOpen", Value::Bool(true)),
            ("SwingAngle", Value::Number(45.0)),
        ],
    );
    // IsOpen when made: it stands open at once.
    let leaf = leaf_middle(&world, door);
    // Half way between across (z 0.4) and square to the wall (2.2).
    assert!(leaf.z > 1.3 && leaf.z < 1.9, "{leaf:?}");
    world
        .set_property(door, "SwingAngle", Value::Number(90.0))
        .unwrap();
    run(&mut generators, &mut world, 0.1);
    let leaf = leaf_middle(&world, door);
    assert!(leaf.z > 2.0, "{leaf:?}");
}

#[test]
fn a_sliding_door_slides_along_the_inside_face_and_a_pair_slides_one_leaf_over_the_other() {
    let mut generators = Generators::default();
    let (mut world, door) = house(&mut generators, &[("Operation", operation("Sliding"))]);
    let shut = leaf_middle(&world, door);
    // Hung in front of the inside face (0.5) and its frame.
    assert!(shut.z > 0.55 && shut.z < 0.9, "{shut:?}");
    assert!((shut.x - 10.0).abs() < 1e-3, "{shut:?}");
    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, DOOR_SECONDS + 0.1);
    let open = leaf_middle(&world, door);
    // Slid past its left hinge side (+x), still on its track.
    assert!(open.x > 13.0, "{open:?}");
    assert!((open.z - shut.z).abs() < 1e-3, "{open:?}");

    let mut generators = Generators::default();
    let (mut world, door) = house(
        &mut generators,
        &[
            ("Operation", operation("Sliding")),
            ("Leaves", Value::Number(2.0)),
            ("Width", Value::Number(6.0)),
        ],
    );
    let shut = at(&world, door, "Leaf");
    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, DOOR_SECONDS + 0.1);
    let open = at(&world, door, "Leaf");
    let moved: Vec<f32> = shut
        .iter()
        .zip(&open)
        .map(|(a, b)| (a.0 - b.0).length())
        .collect();
    assert!(
        moved.iter().filter(|&&m| m < 1e-3).count() >= 1,
        "{moved:?}"
    );
    assert!(moved.iter().any(|&m| m > 2.0), "{moved:?}");
    // On two tracks, so the moving leaf passes in front of the other.
    let depths: Vec<f32> = open.iter().map(|(p, _)| p.z).collect();
    assert!(
        depths.iter().any(|&z| (z - depths[0]).abs() > 0.15),
        "{depths:?}"
    );
}

#[test]
fn a_roll_up_door_rolls_its_curtain_up_into_a_box_over_the_head() {
    let mut generators = Generators::default();
    let (mut world, door) = house(
        &mut generators,
        &[
            ("Operation", operation("RollUp")),
            ("Width", Value::Number(8.0)),
        ],
    );
    let shut = at(&world, door, "Leaf");
    assert_eq!(shut.len(), 1, "one curtain");
    assert!(shut[0].1.y > 6.5, "{shut:?}");
    assert_eq!(at(&world, door, "Drum").len(), 1);
    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, DOOR_SECONDS + 0.1);
    let open = at(&world, door, "Leaf");
    assert!(open[0].1.y < 0.5, "rolled up: {open:?}");
    assert!(open[0].0.y > 6.5, "at the head: {open:?}");
}

#[test]
fn a_door_has_a_threshold_and_a_prompt_that_says_open_close_or_locked() {
    let mut generators = Generators::default();
    let (mut world, door) = house(&mut generators, &[]);
    let threshold = at(&world, door, "Threshold");
    assert_eq!(threshold.len(), 1);
    assert!(
        threshold[0].0.y < 0.1 && threshold[0].1.x > 3.9,
        "{threshold:?}"
    );
    let prompt = world
        .descendants_iter(door)
        .find(|&id| world.get(id).unwrap().name() == DOOR_PROMPT)
        .expect("a prompt");
    let text = |world: &World| {
        world
            .get(prompt)
            .unwrap()
            .property("ActionText")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        world.get(prompt).unwrap().class(),
        ClassName::ProximityPrompt
    );
    assert_eq!(text(&world), "Open");
    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, 0.05);
    assert_eq!(text(&world), "Close");
    world
        .set_property(door, "IsLocked", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, 0.05);
    assert_eq!(text(&world), "Locked");

    // A door only scripts open has none, and neither has a doorway.
    let (world, door) = house(
        &mut Generators::default(),
        &[("Interactive", Value::Bool(false))],
    );
    assert!(
        world
            .descendants_iter(door)
            .all(|id| world.get(id).unwrap().class() != ClassName::ProximityPrompt)
    );
    let (world, door) = house(
        &mut Generators::default(),
        &[("Leaves", Value::Number(0.0))],
    );
    assert!(at(&world, door, "Threshold").is_empty());
    assert!(
        world
            .descendants_iter(door)
            .all(|id| world.get(id).unwrap().class() != ClassName::ProximityPrompt)
    );
}

#[test]
fn opening_a_door_leaves_the_rest_of_the_plan_alone() {
    let mut generators = Generators::default();
    let (mut world, door) = house(&mut generators, &[]);
    let plan = world.get(door).unwrap().parent().unwrap();
    let before: Vec<Vec<InstanceId>> = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .map(|&item| world.get(item).unwrap().children().to_vec())
        .collect();
    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    world
        .set_property(door, "IsLocked", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, 0.2);
    let after: Vec<Vec<InstanceId>> = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .map(|&item| world.get(item).unwrap().children().to_vec())
        .collect();
    assert_eq!(before, after);
}

#[test]
fn a_doors_threshold_sits_at_the_floor_and_caps_an_outside_wall_and_its_grain_runs_along() {
    let mut generators = Generators::default();
    let (mut world, door) = house(&mut generators, &[]);
    // In the outside wall at z 0 (1 thick, the house on +z): on the floor,
    // from 0.12 past the outside face to the inside face.
    let threshold = at(&world, door, "Threshold");
    let (center, size) = threshold[0];
    assert!((center.y - size.y / 2.0).abs() < 1e-3, "{threshold:?}");
    assert!(
        (center.z - size.z / 2.0 + 0.62).abs() < 1e-3,
        "{threshold:?}"
    );
    assert!(
        (center.z + size.z / 2.0 - 0.5).abs() < 1e-3,
        "{threshold:?}"
    );
    // Pieces lying across have their texture turned a quarter, so wood's
    // grain runs along them; the jambs standing up don't.
    let turned = |name: &str| -> Vec<f64> {
        world
            .get(door)
            .unwrap()
            .children()
            .iter()
            .map(|&id| world.get(id).unwrap())
            .filter(|part| part.name() == name)
            .map(|part| {
                part.property("TextureRotation")
                    .and_then(Value::as_number)
                    .unwrap_or(0.0)
            })
            .collect()
    };
    assert_eq!(turned("Threshold"), [90.0]);
    let mut frames = turned("Frame");
    frames.sort_by(f64::total_cmp);
    assert_eq!(frames, [0.0, 0.0, 90.0], "two jambs and a head");
    // An inside wall's door: no nose.
    let plan = world.get(door).unwrap().parent().unwrap();
    let inside = crate::floor_plan_tests::wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    let through = crate::floor_plan_tests::opening(&mut world, plan, inside, "Door");
    world
        .set_property(through, "Offset", Value::Number(10.0))
        .unwrap();
    world
        .set_property(through, "Sill", Value::Number(0.0))
        .unwrap();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let threshold = at(&world, through, "Threshold");
    assert!((threshold[0].1.z - 1.0).abs() < 1e-3, "{threshold:?}");
}

#[test]
fn a_door_that_opens_as_you_walk_up_has_no_prompt() {
    let mut generators = Generators::default();
    let opens = Value::EnumItem(EnumItem {
        enum_name: "DoorOpens".to_owned(),
        item: "WhenNear".to_owned(),
    });
    let (world, door) = house(&mut generators, &[("Opens", opens)]);
    assert!(
        !world
            .descendants_iter(door)
            .any(|id| world.get(id).unwrap().name() == DOOR_PROMPT),
        "the server opens it as a player walks up (`gameplay::doors`)"
    );
    assert!(
        !at(&world, door, "Leaf").is_empty(),
        "still a door that moves"
    );
}
