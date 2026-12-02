use std::collections::BTreeMap;

use axcenity_core::{ClassName, InstanceId, Value, World};

use super::*;
use crate::items::{ItemDef, Ledger, give, move_item};

fn defs() -> BTreeMap<String, ItemDef> {
    let gear = |slot: &str| ItemDef {
        equip_slot: slot.to_owned(),
        ..ItemDef::default()
    };
    BTreeMap::from([
        ("weapons:sword".to_owned(), gear("MainHand")),
        ("weapons:axe".to_owned(), gear("MainHand")),
        ("armour:helm".to_owned(), gear("Head")),
        (
            "armour:crown".to_owned(),
            ItemDef {
                requires: r#"{ "attribute": "Level", "atLeast": 5 }"#.to_owned(),
                ..gear("Head")
            },
        ),
        (
            "potions:heal".to_owned(),
            ItemDef {
                max_stack: 5,
                ..ItemDef::default()
            },
        ),
    ])
}

fn child(world: &mut World, parent: InstanceId, class: ClassName, name: &str) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

/// A Model "Knight" with a Bag holding a sword, an axe, a helm, a crown
/// and 3 potions, and Gear (`Head, MainHand`).
fn knight(world: &mut World) -> (InstanceId, InstanceId, InstanceId) {
    let workspace = world.workspace();
    let knight = child(world, workspace, ClassName::Model, "Knight");
    let bag = child(world, knight, ClassName::ItemContainer, "Bag");
    let gear = child(world, knight, ClassName::ItemContainer, "Gear");
    world
        .set_property(
            gear,
            "EquipmentSlots",
            Value::String(" Head, MainHand,Head".into()),
        )
        .unwrap();
    let defs = defs();
    let mut ledger = Ledger::default();
    for (item, count) in [
        ("weapons:sword", 1),
        ("weapons:axe", 1),
        ("armour:helm", 1),
        ("armour:crown", 1),
        ("potions:heal", 3),
    ] {
        give(world, &defs, &mut ledger, bag, item, count, BTreeMap::new()).unwrap();
    }
    (knight, bag, gear)
}

fn id_of(world: &World, container: InstanceId, item: &str) -> ItemId {
    world
        .items()
        .records(container)
        .iter()
        .find(|record| record.item == item)
        .unwrap()
        .id
}

fn items_in(world: &World, container: InstanceId) -> Vec<String> {
    world
        .items()
        .records(container)
        .iter()
        .map(|record| record.item.clone())
        .collect()
}

#[test]
fn equipping_fills_the_items_slot_and_swaps_out_what_was_there() {
    let mut world = World::new();
    let defs = defs();
    let (_, bag, gear) = knight(&mut world);
    let sword = id_of(&world, bag, "weapons:sword");
    equip(&mut world, &defs, bag, gear, sword).unwrap();
    assert_eq!(items_in(&world, gear), ["weapons:sword"]);
    // A whole record keeps its ID.
    assert_eq!(equipped_in(&world, &defs, gear, "MainHand"), Some(sword));

    let axe = id_of(&world, bag, "weapons:axe");
    equip(&mut world, &defs, bag, gear, axe).unwrap();
    assert_eq!(items_in(&world, gear), ["weapons:axe"]);
    assert!(items_in(&world, bag).contains(&"weapons:sword".to_owned()));
    let helm = id_of(&world, bag, "armour:helm");
    equip(&mut world, &defs, bag, gear, helm).unwrap();
    assert_eq!(items_in(&world, gear), ["weapons:axe", "armour:helm"]);

    // Refusals change nothing.
    let before = world.items().clone();
    let potion = id_of(&world, bag, "potions:heal");
    assert_eq!(
        equip(&mut world, &defs, bag, gear, potion),
        Err("potions:heal isn't equipment: it has no EquipSlot".to_owned())
    );
    assert_eq!(
        move_item(&mut world, &defs, bag, gear, potion, None),
        Err("Gear holds equipment, and potions:heal has no EquipSlot".to_owned())
    );
    let sword = id_of(&world, bag, "weapons:sword");
    assert_eq!(
        move_item(&mut world, &defs, bag, gear, sword, None),
        Err("Gear's MainHand slot holds weapons:axe; unequip it first".to_owned())
    );
    assert_eq!(
        equip(&mut world, &defs, bag, bag, sword),
        Err("Bag isn't equipment: it has no EquipmentSlots".to_owned())
    );
    assert_eq!(
        unequip(&mut world, &defs, gear, "Feet", bag),
        Err("Gear has no Feet slot (it has Head, MainHand)".to_owned())
    );
    assert_eq!(*world.items(), before);

    unequip(&mut world, &defs, gear, "Head", bag).unwrap();
    assert_eq!(items_in(&world, gear), ["weapons:axe"]);
    assert_eq!(
        unequip(&mut world, &defs, gear, "Head", bag),
        Err("Gear's Head slot is empty".to_owned())
    );
    // A slot's free again once emptied, so a plain move fits too.
    move_item(&mut world, &defs, bag, gear, helm, None).unwrap();
    assert_eq!(equipped_in(&world, &defs, gear, "Head"), Some(helm));
}

#[test]
fn an_item_is_equipped_only_when_its_holder_meets_its_requires() {
    let mut world = World::new();
    let defs = defs();
    let (knight, bag, gear) = knight(&mut world);
    let crown = id_of(&world, bag, "armour:crown");
    let refused = equip(&mut world, &defs, bag, gear, crown).unwrap_err();
    assert!(
        refused.starts_with("Knight doesn't meet armour:crown's Requires ("),
        "{refused}"
    );
    world
        .set_attribute(knight, "Level", Some(Value::Number(6.0)))
        .unwrap();
    equip(&mut world, &defs, bag, gear, crown).unwrap();
    assert_eq!(items_in(&world, gear), ["armour:crown"]);

    // Equipment with no one to wear it can't check a Requires.
    let workspace = world.workspace();
    let loose = child(&mut world, workspace, ClassName::ItemContainer, "Rack");
    world
        .set_property(loose, "EquipmentSlots", Value::String("Head".into()))
        .unwrap();
    unequip(&mut world, &defs, gear, "Head", bag).unwrap();
    assert_eq!(holder(&world, loose), None);
    assert_eq!(
        equip(&mut world, &defs, bag, loose, crown),
        Err("Rack has no one to wear armour:crown, to check its Requires".to_owned())
    );
    let helm = id_of(&world, bag, "armour:helm");
    equip(&mut world, &defs, bag, loose, helm).unwrap();
}

#[test]
fn a_players_equipment_is_worn_by_their_character() {
    let mut world = World::new();
    let players = world.players();
    let player = child(&mut world, players, ClassName::Player, "Bob");
    let gear = child(&mut world, player, ClassName::ItemContainer, "Equipment");
    assert_eq!(holder(&world, gear), None);
    let workspace = world.workspace();
    let character = child(&mut world, workspace, ClassName::Model, "Bob");
    world
        .set_property(player, "Character", Value::Instance(Some(character)))
        .unwrap();
    assert_eq!(holder(&world, gear), Some(character));
}
