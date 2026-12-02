use std::collections::BTreeMap;

use axcenity_core::items::ItemId;
use axcenity_core::{ClassName, InstanceId, Value, World};

use super::*;

fn defs() -> BTreeMap<String, ItemDef> {
    let def = |max_stack, weight: f64, category: &str| ItemDef {
        max_stack,
        weight,
        category: category.to_owned(),
        ..ItemDef::default()
    };
    BTreeMap::from([
        (
            "weapons:sword".to_owned(),
            ItemDef {
                durability: Some(100.0),
                ..def(1, 4.0, "Weapon.Sword")
            },
        ),
        ("potions:heal".to_owned(), def(5, 0.5, "Consumable.Potion")),
        ("ores:iron".to_owned(), def(20, 1.0, "Material")),
    ])
}

fn container(
    world: &mut World,
    name: &str,
    slots: f64,
    max_weight: f64,
    accepts: &str,
) -> InstanceId {
    let id = world.create(ClassName::ItemContainer).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Slots", Value::Number(slots))
        .unwrap();
    world
        .set_property(id, "MaxWeight", Value::Number(max_weight))
        .unwrap();
    world
        .set_property(id, "Accepts", Value::String(accepts.into()))
        .unwrap();
    id
}

fn counts(world: &World, container: InstanceId) -> Vec<(String, u32)> {
    world
        .items()
        .records(container)
        .iter()
        .map(|record| (record.item.clone(), record.count))
        .collect()
}

fn no_attributes() -> BTreeMap<String, Value> {
    BTreeMap::new()
}

#[test]
fn giving_tops_up_stacks_then_makes_records_all_or_nothing() {
    let mut world = World::new();
    let defs = defs();
    let mut ledger = Ledger::default();
    let bag = container(&mut world, "Bag", 3.0, 0.0, "");
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag,
        "potions:heal",
        3,
        no_attributes(),
    )
    .unwrap();
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag,
        "potions:heal",
        4,
        no_attributes(),
    )
    .unwrap();
    assert_eq!(
        counts(&world, bag),
        [("potions:heal".into(), 5), ("potions:heal".into(), 2)]
    );
    // A sword fills the last slot; a second doesn't fit, and nothing changes.
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag,
        "weapons:sword",
        1,
        no_attributes(),
    )
    .unwrap();
    assert_eq!(world.items().records(bag)[2].durability, Some(100.0));
    let before = world.items().clone();
    assert_eq!(
        give(
            &mut world,
            &defs,
            &mut ledger,
            bag,
            "potions:heal",
            4,
            no_attributes()
        ),
        Err("Bag is full (3 slots)".to_owned())
    );
    assert_eq!(*world.items(), before);
    assert_eq!(
        give(
            &mut world,
            &defs,
            &mut ledger,
            bag,
            "gems:ruby",
            1,
            no_attributes()
        ),
        Err("there's no item gems:ruby".to_owned())
    );
    // Different attributes don't stack.
    let bag2 = container(&mut world, "Bag2", 0.0, 0.0, "");
    let named = BTreeMap::from([("Name".to_owned(), Value::String("Ash".into()))]);
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag2,
        "potions:heal",
        1,
        named,
    )
    .unwrap();
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag2,
        "potions:heal",
        1,
        no_attributes(),
    )
    .unwrap();
    assert_eq!(world.items().records(bag2).len(), 2);
    assert_eq!(ledger.given["potions:heal"], 9);
}

#[test]
fn weight_and_categories_limit_what_a_container_takes() {
    let mut world = World::new();
    let defs = defs();
    let mut ledger = Ledger::default();
    let pack = container(&mut world, "Pack", 0.0, 10.0, "");
    give(
        &mut world,
        &defs,
        &mut ledger,
        pack,
        "ores:iron",
        8,
        no_attributes(),
    )
    .unwrap();
    assert_eq!(
        give(
            &mut world,
            &defs,
            &mut ledger,
            pack,
            "weapons:sword",
            1,
            no_attributes()
        ),
        Err("1 weapons:sword weigh 4, and Pack has room for 2 more".to_owned())
    );
    let rack = container(&mut world, "Rack", 0.0, 0.0, "Weapon");
    give(
        &mut world,
        &defs,
        &mut ledger,
        rack,
        "weapons:sword",
        1,
        no_attributes(),
    )
    .unwrap();
    assert_eq!(
        give(
            &mut world,
            &defs,
            &mut ledger,
            rack,
            "ores:iron",
            1,
            no_attributes()
        ),
        Err("Rack takes only Weapon items, and ores:iron is Material".to_owned())
    );
    assert_eq!(weight(&defs, world.items().records(pack)), Ok(8.0));
    let part = world.create(ClassName::Part).unwrap();
    assert!(
        give(
            &mut world,
            &defs,
            &mut ledger,
            part,
            "ores:iron",
            1,
            no_attributes()
        )
        .unwrap_err()
        .contains("not an ItemContainer")
    );
}

#[test]
fn moving_keeps_ids_merges_and_refuses_what_doesnt_fit() {
    let mut world = World::new();
    let defs = defs();
    let mut ledger = Ledger::default();
    let bag = container(&mut world, "Bag", 0.0, 0.0, "");
    let chest = container(&mut world, "Chest", 2.0, 0.0, "");
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag,
        "weapons:sword",
        1,
        no_attributes(),
    )
    .unwrap();
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag,
        "potions:heal",
        5,
        no_attributes(),
    )
    .unwrap();
    give(
        &mut world,
        &defs,
        &mut ledger,
        chest,
        "potions:heal",
        3,
        no_attributes(),
    )
    .unwrap();
    let sword = world.items().records(bag)[0].id;
    let potions = world.items().records(bag)[1].id;

    move_item(&mut world, &defs, bag, chest, sword, None).unwrap();
    assert_eq!(world.items().find(sword).map(|(c, _)| c), Some(chest));
    // Two potions stack onto the chest's 3.
    move_item(&mut world, &defs, bag, chest, potions, Some(2)).unwrap();
    assert_eq!(counts(&world, chest)[0], ("potions:heal".into(), 5));
    assert_eq!(counts(&world, bag), [("potions:heal".into(), 3)]);
    // The other 3 would need a third slot.
    let before = world.items().clone();
    assert_eq!(
        move_item(&mut world, &defs, bag, chest, potions, None),
        Err("Chest is full (2 slots)".to_owned())
    );
    assert_eq!(*world.items(), before);
    assert!(move_item(&mut world, &defs, bag, chest, ItemId(999), None).is_err());

    // All back, all or nothing.
    move_all(&mut world, &defs, chest, bag).unwrap();
    assert!(world.items().records(chest).is_empty());
    assert_eq!(world.items().find(sword).map(|(c, _)| c), Some(bag));
}

#[test]
fn splitting_and_swapping_slots() {
    let mut world = World::new();
    let defs = defs();
    let mut ledger = Ledger::default();
    let bag = container(&mut world, "Bag", 3.0, 0.0, "");
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag,
        "potions:heal",
        5,
        no_attributes(),
    )
    .unwrap();
    give(
        &mut world,
        &defs,
        &mut ledger,
        bag,
        "ores:iron",
        1,
        no_attributes(),
    )
    .unwrap();
    let potions = world.items().records(bag)[0].id;
    let half = split(&mut world, bag, potions, 2).unwrap();
    assert_ne!(half, potions);
    assert_eq!(
        counts(&world, bag),
        [
            ("potions:heal".into(), 3),
            ("potions:heal".into(), 2),
            ("ores:iron".into(), 1)
        ]
    );
    assert!(
        split(&mut world, bag, potions, 1)
            .unwrap_err()
            .contains("full")
    );
    assert!(split(&mut world, bag, half, 2).is_err());
    swap(&mut world, bag, 1, 3).unwrap();
    assert_eq!(counts(&world, bag)[0], ("ores:iron".into(), 1));
    assert!(swap(&mut world, bag, 0, 4).is_err());

    // Taking by item takes from the last stacks first.
    take(
        &mut world,
        &mut ledger,
        bag,
        &Target::Item("potions:heal".into()),
        Some(4),
    )
    .unwrap();
    assert_eq!(count(&world, bag, "potions:heal"), 1);
    assert_eq!(
        take(
            &mut world,
            &mut ledger,
            bag,
            &Target::Item("potions:heal".into()),
            Some(2)
        ),
        Err("Bag has 1 potions:heal, not 2".to_owned())
    );
    change(&mut world, bag, half, |record| {
        record.durability = Some(3.0)
    })
    .ok();
    assert_eq!(ledger.taken["potions:heal"], 4);
}

/// Thousands of random gives, takes, moves, splits and swaps between four
/// containers: the store's totals plus what destroyed containers took
/// always equal what was given minus what was taken.
#[test]
fn random_operations_never_make_or_lose_items() {
    let mut world = World::new();
    let defs = defs();
    let mut ledger = Ledger::default();
    let containers: Vec<InstanceId> = (0..4)
        .map(|i| container(&mut world, &format!("C{i}"), 6.0, 40.0, ""))
        .collect();
    let items = ["weapons:sword", "potions:heal", "ores:iron"];
    // A small fixed-seed generator, so a failure repeats.
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let mut worked = 0;
    for step in 0..5000 {
        let a = containers[next(4) as usize];
        let b = containers[next(4) as usize];
        let item = items[next(3) as usize];
        let records = world.items().records(a).to_vec();
        let pick =
            (!records.is_empty()).then(|| records[next(records.len() as u64) as usize].clone());
        let result = match next(6) {
            0 => give(
                &mut world,
                &defs,
                &mut ledger,
                a,
                item,
                1 + next(7) as u32,
                no_attributes(),
            ),
            1 => take(
                &mut world,
                &mut ledger,
                a,
                &Target::Item(item.into()),
                Some(1 + next(3) as u32),
            ),
            2 => match &pick {
                Some(record) => move_item(
                    &mut world,
                    &defs,
                    a,
                    b,
                    record.id,
                    Some(1 + next(u64::from(record.count)) as u32),
                ),
                None => Err("empty".into()),
            },
            3 => match &pick {
                Some(record) if record.count > 1 => split(&mut world, a, record.id, 1).map(|_| ()),
                _ => Err("nothing to split".into()),
            },
            4 => swap(&mut world, a, 1 + next(6) as usize, 1 + next(6) as usize),
            _ => move_all(&mut world, &defs, a, b),
        };
        worked += usize::from(result.is_ok());
        let totals = world.items().totals();
        for item in items {
            let held = totals.get(item).copied().unwrap_or(0);
            let given = ledger.given.get(item).copied().unwrap_or(0);
            let taken = ledger.taken.get(item).copied().unwrap_or(0);
            assert_eq!(held, given - taken, "{item} after step {step}");
        }
        // Limits always hold, and every ID is unique.
        let mut ids = std::collections::HashSet::new();
        for &c in &containers {
            let records = world.items().records(c);
            assert!(records.len() <= 6);
            assert!(weight(&defs, records).unwrap() <= 40.0 + 1e-9);
            for record in records {
                assert!(record.count >= 1 && record.count <= defs[&record.item].max_stack);
                assert!(ids.insert(record.id));
            }
        }
    }
    assert!(worked > 1000, "only {worked} operations worked");

    // A destroyed container's records are counted as lost.
    world.destroy(containers[0]).unwrap();
    let totals = world.items().totals();
    for item in items {
        let held = totals.get(item).copied().unwrap_or(0);
        let lost = world.items().lost().get(item).copied().unwrap_or(0);
        assert_eq!(
            held + lost,
            ledger.given.get(item).copied().unwrap_or(0)
                - ledger.taken.get(item).copied().unwrap_or(0)
        );
    }
}
