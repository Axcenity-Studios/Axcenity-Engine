//! Breakable floor plans (weathering stage 3): with `Breakable` on, the
//! plan's glass, door leaves and railings get Fractures whose pieces are
//! cut in memory, alike panes share one cut, and what broke isn't made
//! again.

use axcenity_core::breakable::{BREAKS_WITH, BROKEN_PIECES, PIECE_KEY};
use axcenity_core::{ClassName, InstanceId, Value, Vector2, World};

use crate::Generators;
use crate::floor_plan_tests::{assets, floor_plan, opening, square};

/// A square house with a window and a door on its first wall, and a
/// railing of its own, made with `Breakable` set to `breakable`.
fn house(breakable: bool) -> (World, Generators, InstanceId, [InstanceId; 3]) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    world
        .set_property(plan, "Breakable", Value::Bool(breakable))
        .unwrap();
    let walls = square(&mut world, plan);
    let window = opening(&mut world, plan, walls[0], "Window");
    world
        .set_property(window, "Offset", Value::Number(5.0))
        .unwrap();
    world
        .set_property(window, "PanesAcross", Value::Number(2.0))
        .unwrap();
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [
        ("Sill", Value::Number(0.0)),
        ("Height", Value::Number(7.5)),
        ("Offset", Value::Number(14.0)),
    ] {
        world.set_property(door, name, value).unwrap();
    }
    let railing = world.create(ClassName::PlanRailing).unwrap();
    world.set_parent(railing, Some(plan)).unwrap();
    world
        .set_property(railing, "Start", Value::Vector2(Vector2::new(30.0, 0.0)))
        .unwrap();
    world
        .set_property(railing, "End", Value::Vector2(Vector2::new(36.0, 0.0)))
        .unwrap();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets()).is_empty());
    (world, generators, plan, [window, door, railing])
}

/// `item`'s parts named `name`, with their Fracture if they have one.
fn pieces(world: &World, item: InstanceId, name: &str) -> Vec<(InstanceId, Option<InstanceId>)> {
    world
        .get(item)
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| world.get(id).unwrap().name() == name)
        .map(|&id| {
            let fracture = world
                .get(id)
                .unwrap()
                .children()
                .iter()
                .copied()
                .find(|&child| world.get(child).unwrap().class() == ClassName::Fracture);
            (id, fracture)
        })
        .collect()
}

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .unwrap()
        .as_number()
        .unwrap()
}

#[test]
fn a_breakable_plans_glass_doors_and_railings_get_fractures_with_pieces_in_memory() {
    let (world, _, _, [window, door, railing]) = house(true);
    let glass = pieces(&world, window, "Glass");
    assert!(!glass.is_empty());
    let mut files = Vec::new();
    for &(part, fracture) in &glass {
        let fracture = fracture.expect("every pane can break");
        let file = world.get(fracture).unwrap().property("PiecesId").unwrap();
        let file = file.as_str().unwrap().to_owned();
        assert!(file.starts_with(":runtime/breakable-"), "{file}");
        assert!(number(&world, fracture, "Pieces") >= 4.0);
        // Its key, for when it breaks.
        assert!(world.get(part).unwrap().attribute(PIECE_KEY).is_some());
        files.push(file);
    }
    // The window's panes are alike, so they share one cut, which the
    // assets keep and load as models (the whole and each piece).
    files.dedup();
    assert_eq!(files.len(), 1, "{files:?}");
    // The door's leaf comes off whole and with its handle.
    let leaf = pieces(&world, door, "Leaf");
    let handle = pieces(&world, door, "Handle");
    assert!(!leaf.is_empty() && !handle.is_empty());
    for (_, fracture) in leaf.iter().chain(&handle) {
        let fracture = fracture.expect("the leaf can come off");
        assert_eq!(number(&world, fracture, "Pieces"), 1.0);
        assert_eq!(
            world.get(fracture).unwrap().attribute(BREAKS_WITH),
            Some(&Value::String("Leaf0".to_owned()))
        );
    }
    // The railing's wood breaks in a few pieces, and nothing holds it up
    // by its connections: every piece shatters.
    let balusters = pieces(&world, railing, "Baluster");
    assert!(balusters.len() > 5);
    // Its handrail is swept (a MeshPart), and breaks too.
    let handrails = pieces(&world, railing, "Handrail");
    assert!(!handrails.is_empty());
    for &(part, _) in &handrails {
        assert_eq!(world.get(part).unwrap().class(), ClassName::MeshPart);
    }
    for (_, fracture) in balusters.iter().chain(&handrails) {
        let fracture = fracture.expect("the railing can break");
        let count = number(&world, fracture, "Pieces");
        assert!((2.0..=6.0).contains(&count), "{count}");
        assert_eq!(number(&world, fracture, "LoadStrength"), 0.0);
        let mode = world.get(fracture).unwrap().property("DamageMode").unwrap();
        assert!(format!("{mode:?}").contains("Shatter"), "{mode:?}");
    }
    // Walls aren't breakable.
    let wall_parts = world
        .all_of(ClassName::Fracture)
        .filter(|&f| {
            let part = world.get(f).unwrap().parent().unwrap();
            world.get(part).unwrap().name() == "Wall"
        })
        .count();
    assert_eq!(wall_parts, 0);
}

#[test]
fn a_plan_that_isnt_breakable_makes_no_fractures() {
    let (world, ..) = house(false);
    assert_eq!(world.all_of(ClassName::Fracture).count(), 0);
}

#[test]
fn what_broke_is_left_out_when_the_plan_is_made_again() {
    let (mut world, mut generators, _, [window, ..]) = house(true);
    let before = pieces(&world, window, "Glass");
    assert!(before.len() >= 2, "{}", before.len());
    let gone = world
        .get(before[0].0)
        .unwrap()
        .attribute(PIECE_KEY)
        .cloned()
        .unwrap();
    world
        .set_attribute(window, BROKEN_PIECES, Some(gone.clone()))
        .unwrap();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let after = pieces(&world, window, "Glass");
    assert_eq!(after.len(), before.len() - 1);
    // The rest keep their own keys, so the next to break is noted as
    // itself, not as the one before it.
    for (part, _) in after {
        assert_ne!(world.get(part).unwrap().attribute(PIECE_KEY), Some(&gone));
    }
}

#[test]
fn an_old_weathering_weakens_the_wood() {
    let (world, ..) = house(true);
    let threshold = |world: &World| {
        world
            .all_of(ClassName::Fracture)
            .find(|&f| {
                let part = world.get(f).unwrap().parent().unwrap();
                world.get(part).unwrap().name() == "Baluster"
            })
            .map(|f| number(world, f, "Threshold"))
            .unwrap()
    };
    let new = threshold(&world);
    let (mut world, mut generators, plan, _) = house(true);
    let weathering = world.create(ClassName::Weathering).unwrap();
    world.set_parent(weathering, Some(plan)).unwrap();
    world
        .set_property(weathering, "Age", Value::Number(1.0))
        .unwrap();
    // Made again with it there.
    world
        .set_property(plan, "WallHeight", Value::Number(9.0))
        .unwrap();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let old = threshold(&world);
    assert!((old - new * 0.5).abs() < 1e-6, "{old} against {new}");
}

#[test]
fn each_leaf_of_a_double_door_comes_off_on_its_own() {
    let (mut world, mut generators, _, [_, door, _]) = house(true);
    world
        .set_property(door, "Leaves", Value::Number(2.0))
        .unwrap();
    world
        .set_property(door, "Width", Value::Number(6.0))
        .unwrap();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let group = |name: &str| -> Vec<String> {
        pieces(&world, door, name)
            .into_iter()
            .map(|(_, fracture)| {
                match world.get(fracture.unwrap()).unwrap().attribute(BREAKS_WITH) {
                    Some(Value::String(group)) => group.clone(),
                    other => panic!("{other:?}"),
                }
            })
            .collect()
    };
    let leaves = group("Leaf");
    let handles = group("Handle");
    assert!(
        leaves.len() >= 2 && handles.len() >= 2,
        "{leaves:?} {handles:?}"
    );
    let mut groups: Vec<_> = leaves.iter().chain(&handles).cloned().collect();
    groups.sort();
    groups.dedup();
    assert_eq!(groups, ["Leaf0", "Leaf1"]);
    // Each leaf's handle goes with that leaf.
    assert_eq!(leaves.first(), handles.first());
    assert_eq!(leaves.last(), handles.last());
}
