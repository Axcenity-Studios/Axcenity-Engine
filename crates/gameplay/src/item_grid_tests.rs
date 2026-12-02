use std::collections::BTreeMap;

use axcenity_assets::{Assets, Cell, ColumnType, DataTable, data_table_path};
use axcenity_core::items::{GridCell, grid_cells};
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_script::{OutputKind, ScriptRuntime};

use super::*;
use crate::item_dropped;
use crate::items::{Ledger, give};

fn assets() -> Assets {
    let mut table = DataTable {
        kind: Some("items".into()),
        ..DataTable::default()
    };
    for (name, kind) in [
        ("DisplayName", ColumnType::String),
        ("Icon", ColumnType::String),
        ("Rarity", ColumnType::String),
        ("EquipSlot", ColumnType::String),
        ("MaxStack", ColumnType::Integer),
        ("Durability", ColumnType::Number),
    ] {
        table.add_column(name, kind).unwrap();
    }
    for (key, name, slot, stack, durability) in [
        ("sword", "Iron Sword", "MainHand", 1, 40.0),
        ("helm", "Helm", "Head", 1, 0.0),
        ("heal", "Healing Potion", "", 5, 0.0),
    ] {
        let row = table.add_row(key, None);
        let text = |s: &str| Cell::Text(s.into());
        table.set_cell(&row, "DisplayName", text(name)).unwrap();
        table
            .set_cell(&row, "Icon", text(&format!("icons/{key}.png")))
            .unwrap();
        table.set_cell(&row, "Rarity", text("Rare")).unwrap();
        table.set_cell(&row, "EquipSlot", text(slot)).unwrap();
        table
            .set_cell(&row, "MaxStack", Cell::Integer(stack))
            .unwrap();
        table
            .set_cell(&row, "Durability", Cell::Number(durability))
            .unwrap();
    }
    let assets = Assets::new(std::env::temp_dir().join("axcenity-item-grid-tests"));
    assets.put_data_table(&data_table_path("loot"), table);
    assets
}

fn child(world: &mut World, parent: InstanceId, class: ClassName, name: &str) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

struct Setup {
    world: World,
    runtime: ScriptRuntime,
    backpack: InstanceId,
    gear: InstanceId,
    bag_grid: InstanceId,
    gear_grid: InstanceId,
}

/// The local player with a Backpack (a sword, a helm, 3 potions) and
/// Equipment (`Head, MainHand`), and a Screen with a grid for each, found
/// by `ContainerName`.
fn setup() -> Setup {
    let mut world = World::new();
    let mut runtime = crate::script_runtime();
    let assets = assets();
    runtime.set_assets(assets.clone());
    runtime.step(&mut world, 0.0);
    let player = runtime.local_player().unwrap();
    let backpack = child(&mut world, player, ClassName::ItemContainer, "Backpack");
    let gear = child(&mut world, player, ClassName::ItemContainer, "Equipment");
    world
        .set_property(
            gear,
            "EquipmentSlots",
            Value::String("Head, MainHand".into()),
        )
        .unwrap();
    let mut ledger = Ledger::default();
    for (item, count) in [("loot:sword", 1), ("loot:helm", 1), ("loot:heal", 3)] {
        give(
            &mut world,
            &assets,
            &mut ledger,
            backpack,
            item,
            count,
            BTreeMap::new(),
        )
        .unwrap();
    }
    let workspace = world.workspace();
    let screen = child(&mut world, workspace, ClassName::ScreenGui, "Hud");
    let bag_grid = child(&mut world, screen, ClassName::ItemGrid, "Bag");
    let gear_grid = child(&mut world, screen, ClassName::ItemGrid, "Gear");
    world
        .set_property(
            gear_grid,
            "ContainerName",
            Value::String("Equipment".into()),
        )
        .unwrap();
    runtime.step(&mut world, 0.0);
    Setup {
        world,
        runtime,
        backpack,
        gear,
        bag_grid,
        gear_grid,
    }
}

fn items_in(world: &World, container: InstanceId) -> Vec<String> {
    world
        .items()
        .records(container)
        .iter()
        .map(|record| record.item.clone())
        .collect()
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

fn prints(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .filter(|line| line.kind == OutputKind::Print)
        .map(|line| line.text.replace('\t', " "))
        .collect()
}

#[test]
fn each_grid_shows_the_local_players_container_and_its_items_looks() {
    let Setup {
        world,
        backpack,
        gear,
        bag_grid,
        gear_grid,
        ..
    } = setup();
    let view = world.items().view();
    assert_eq!(view.container_of(bag_grid), Some(backpack));
    assert_eq!(view.container_of(gear_grid), Some(gear));
    let sword = view.look("loot:sword").unwrap();
    assert_eq!(sword.name, "Iron Sword");
    assert_eq!(sword.icon, "icons/sword.png");
    assert_eq!(sword.rarity, "Rare");
    assert_eq!(sword.slot, "MainHand");
    assert_eq!(sword.durability, Some(40.0));
    assert_eq!(view.look("loot:heal").unwrap().durability, None);
    // A plain container: a cell per record, then empty ones up to Slots.
    let cells = grid_cells(&world, backpack);
    assert_eq!(cells.len(), 20);
    assert_eq!(cells.iter().filter(|c| c.record.is_some()).count(), 3);
    // Equipment: a cell per named slot.
    assert_eq!(
        grid_cells(&world, gear),
        [
            GridCell {
                slot: Some("Head".into()),
                record: None
            },
            GridCell {
                slot: Some("MainHand".into()),
                record: None
            },
        ]
    );
}

#[test]
fn dropping_an_item_on_a_grid_asks_for_the_move_it_means() {
    let Setup {
        mut world,
        mut runtime,
        backpack,
        gear,
        bag_grid,
        gear_grid,
    } = setup();
    let script = world.create(ClassName::LocalScript).unwrap();
    world
        .set_parent(script, Some(world.starter_player_scripts()))
        .unwrap();
    runtime.start_script(
        &mut world,
        script,
        "scripts/grid.client.lua",
        r#"
local gear = workspace.Hud.Gear
gear.ItemDropped:Connect(function(id, from, cell)
    print("dropped", typeof(id), from.Name, cell)
end)
"#,
    );
    runtime.fire_changes(&mut world);
    let sword = id_of(&world, backpack, "loot:sword");

    // Onto equipment: Equip.
    let onto_gear = GridDrop {
        from: bag_grid,
        to: gear_grid,
        item: sword,
        cell: Some(0),
    };
    assert!(matches!(
        drop_request(&world, &onto_gear),
        Some(ItemRequest::Equip { .. })
    ));
    item_dropped(&mut runtime, &mut world, onto_gear);
    runtime.step(&mut world, 0.0);
    assert_eq!(items_in(&world, gear), ["loot:sword"]);
    assert_eq!(prints(&mut runtime), ["dropped number Bag 1"]);
    assert_eq!(
        grid_cells(&world, gear)[1],
        GridCell {
            slot: Some("MainHand".into()),
            record: Some(sword)
        }
    );

    // Within a grid: the two cells swap.
    assert_eq!(items_in(&world, backpack), ["loot:helm", "loot:heal"]);
    let helm = id_of(&world, backpack, "loot:helm");
    item_dropped(
        &mut runtime,
        &mut world,
        GridDrop {
            from: bag_grid,
            to: bag_grid,
            item: helm,
            cell: Some(1),
        },
    );
    runtime.step(&mut world, 0.0);
    assert_eq!(items_in(&world, backpack), ["loot:heal", "loot:helm"]);
    // Onto an empty cell past the records, or where it was: nothing.
    for cell in [Some(1), Some(7), None] {
        let drop = GridDrop {
            from: bag_grid,
            to: bag_grid,
            item: helm,
            cell,
        };
        assert_eq!(drop_request(&world, &drop), None, "{cell:?}");
    }

    // Off equipment: Unequip, from the slot it's in.
    item_dropped(
        &mut runtime,
        &mut world,
        GridDrop {
            from: gear_grid,
            to: bag_grid,
            item: sword,
            cell: None,
        },
    );
    runtime.step(&mut world, 0.0);
    assert!(world.items().records(gear).is_empty());
    assert_eq!(items_in(&world, backpack).len(), 3);

    // With MovesItems off, only the event fires.
    world
        .set_property(gear_grid, "MovesItems", Value::Bool(false))
        .unwrap();
    item_dropped(
        &mut runtime,
        &mut world,
        GridDrop {
            from: bag_grid,
            to: gear_grid,
            item: sword,
            cell: None,
        },
    );
    runtime.step(&mut world, 0.0);
    assert!(world.items().records(gear).is_empty());
    assert_eq!(prints(&mut runtime), ["dropped number Bag nil"]);
}

#[test]
fn a_grid_with_a_container_set_shows_that_one_and_a_plain_move_goes_there() {
    let Setup {
        mut world,
        mut runtime,
        backpack,
        bag_grid,
        ..
    } = setup();
    let workspace = world.workspace();
    let chest = child(&mut world, workspace, ClassName::ItemContainer, "Chest");
    let screen = world.find_first_child(workspace, "Hud").unwrap();
    let chest_grid = child(&mut world, screen, ClassName::ItemGrid, "ChestGrid");
    world
        .set_property(chest_grid, "Container", Value::Instance(Some(chest)))
        .unwrap();
    runtime.step(&mut world, 0.0);
    assert_eq!(world.items().view().container_of(chest_grid), Some(chest));
    let potions = id_of(&world, backpack, "loot:heal");
    let drop = GridDrop {
        from: bag_grid,
        to: chest_grid,
        item: potions,
        cell: Some(0),
    };
    assert_eq!(
        drop_request(&world, &drop),
        Some(ItemRequest::Move {
            from: backpack,
            to: chest,
            id: potions,
            count: None
        })
    );
    // A Container that isn't an ItemContainer shows nothing.
    world
        .set_property(chest_grid, "Container", Value::Instance(Some(screen)))
        .unwrap();
    runtime.step(&mut world, 0.0);
    assert_eq!(world.items().view().container_of(chest_grid), None);
    assert_eq!(drop_request(&world, &drop), None);
}
