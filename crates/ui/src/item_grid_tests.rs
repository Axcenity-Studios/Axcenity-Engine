//! ItemGrid: cells from this device's records, and items dragged between grids.

use std::collections::BTreeMap;

use axcenity_core::items::{ItemId, ItemLook, ItemRecord};

use super::*;

fn element(
    world: &mut World,
    parent: InstanceId,
    class: ClassName,
    [x, y, w, h]: [f32; 4],
) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    world
        .set_property(id, "Position", Value::UDim2(UDim2::new(0.0, x, 0.0, y)))
        .unwrap();
    world
        .set_property(id, "Size", Value::UDim2(UDim2::new(0.0, w, 0.0, h)))
        .unwrap();
    id
}

fn record(world: &mut World, item: &str, count: u32, durability: Option<f64>) -> ItemRecord {
    ItemRecord {
        id: world.items_mut().new_id(),
        item: item.to_owned(),
        count,
        durability,
        attributes: BTreeMap::new(),
    }
}

struct Grids {
    world: World,
    bag_grid: InstanceId,
    gear_grid: InstanceId,
    sword: ItemId,
}

/// A Bag (3 slots: a sword at 30 of 40 durability, 4 potions) and Gear
/// (`Head, MainHand`, empty), each shown by a 200 × 80 grid, as gameplay
/// would set the view up.
fn grids() -> Grids {
    let mut world = World::new();
    let workspace = world.workspace();
    let bag = world.create(ClassName::ItemContainer).unwrap();
    world.set_parent(bag, Some(workspace)).unwrap();
    world
        .set_property(bag, "Slots", Value::Number(3.0))
        .unwrap();
    let gear = world.create(ClassName::ItemContainer).unwrap();
    world.set_parent(gear, Some(workspace)).unwrap();
    world
        .set_property(
            gear,
            "EquipmentSlots",
            Value::String("Head,MainHand".into()),
        )
        .unwrap();
    let sword = record(&mut world, "loot:sword", 1, Some(30.0));
    let potions = record(&mut world, "loot:heal", 4, None);
    let sword_id = sword.id;
    world.items_mut().set_records(bag, vec![sword, potions]);
    let gui = world.create(ClassName::ScreenGui).unwrap();
    world.set_parent(gui, Some(workspace)).unwrap();
    let bag_grid = element(
        &mut world,
        gui,
        ClassName::ItemGrid,
        [0.0, 0.0, 200.0, 80.0],
    );
    let gear_grid = element(
        &mut world,
        gui,
        ClassName::ItemGrid,
        [0.0, 100.0, 200.0, 80.0],
    );
    let view = world.items_mut().view_mut();
    view.set_grids(BTreeMap::from([(bag_grid, bag), (gear_grid, gear)]));
    view.set_look(
        "loot:sword",
        ItemLook {
            name: "Iron Sword".into(),
            icon: "icons/sword.png".into(),
            rarity: "Rare".into(),
            durability: Some(40.0),
            slot: "MainHand".into(),
        },
    );
    view.set_look(
        "loot:heal",
        ItemLook {
            name: "Potion".into(),
            ..ItemLook::default()
        },
    );
    Grids {
        world,
        bag_grid,
        gear_grid,
        sword: sword_id,
    }
}

fn texts(layout: &UiLayout) -> Vec<String> {
    layout
        .draw_items
        .iter()
        .filter_map(|item| match item {
            UiDrawItem::Text(text) => Some(text.text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_grid_draws_its_containers_cells_from_this_devices_records() {
    let Grids {
        world, bag_grid, ..
    } = grids();
    let sheets = vec![
        parse_stylesheet(
            "ui.css",
            "ItemGrid { gap: 4px; } ItemGrid::slot { width: 40px; height: 40px; }",
        )
        .0,
    ];
    let layout = layout_ui(&world, 800, 600, &sheets);
    let cells = layout
        .item_grids
        .iter()
        .find(|grid| grid.grid == bag_grid)
        .unwrap();
    // 3 slots, 40 wide and 4 apart, in one row.
    let rects: Vec<[f32; 2]> = cells.cells.iter().map(|(r, _)| [r.x, r.y]).collect();
    assert_eq!(rects, [[0.0, 0.0], [44.0, 0.0], [88.0, 0.0]]);
    assert_eq!(cells.cells[2].1, None);
    let images: Vec<&str> = layout
        .draw_items
        .iter()
        .filter_map(|item| match item {
            UiDrawItem::Image(image) => Some(image.path.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(images, ["icons/sword.png"]);
    let shown = texts(&layout);
    // The potions show their name and count; empty equipment slots their names.
    for text in ["Potion", "4", "Head", "MainHand"] {
        assert!(shown.iter().any(|t| t == text), "{text} in {shown:?}");
    }
    // The sword's durability bar: 30 of 40, in the default green.
    let green: Vec<f32> = layout
        .draw_items
        .iter()
        .filter_map(|item| match item {
            UiDrawItem::Rectangle(r)
                if (r.color[0] - 0x22 as f32 / 255.0).abs() < 0.01
                    && (r.color[1] - 0xc5 as f32 / 255.0).abs() < 0.01 =>
            {
                Some(r.size[0])
            }
            _ => None,
        })
        .collect();
    assert_eq!(green.len(), 1, "{green:?}");
    let inner = 40.0 - 40.0 * 0.12 * 2.0;
    assert!((green[0] - inner * 0.75).abs() < 0.01, "{green:?}");
}

#[test]
fn an_item_dragged_onto_another_grid_is_an_item_dropped_event() {
    let Grids {
        world,
        bag_grid,
        gear_grid,
        sword,
    } = grids();
    let sheets = Vec::new();
    let mut ui = UiInteraction::default();
    ui.layout(&world, (800, 600), &sheets, UiInput::default(), None, 0.0);
    // Down on the sword's cell, moved over the gear grid's second cell.
    assert!(ui.press(&world, [20.0, 20.0]).taken);
    assert_eq!(ui.dragging_item(), None);
    assert!(ui.drag(&world, [90.0, 120.0]).taken);
    assert_eq!(ui.dragging_item(), Some(sword));
    let input = UiInput {
        pointer: Some([90.0, 120.0]),
        ..UiInput::default()
    };
    let layout = ui.layout(&world, (800, 600), &sheets, input, None, 0.0);
    // The ghost follows the pointer.
    assert!(layout.draw_items.iter().any(|item| matches!(
        item,
        UiDrawItem::Image(image) if image.position == [68.0, 98.0]
    )));
    assert!(ui.release(&world, Some([90.0, 120.0])).taken);
    let dropped: Vec<UiEvent> = ui
        .take_events()
        .into_iter()
        .filter(|event| matches!(event, UiEvent::ItemDropped { .. }))
        .collect();
    assert_eq!(
        dropped,
        [UiEvent::ItemDropped {
            from: bag_grid,
            to: gear_grid,
            item: sword,
            cell: Some(1),
        }]
    );

    // A press and release without moving, or on an empty cell, drops nothing.
    ui.layout(&world, (800, 600), &sheets, UiInput::default(), None, 0.0);
    assert!(ui.press(&world, [20.0, 20.0]).taken);
    assert!(ui.release(&world, Some([20.0, 20.0])).taken);
    assert!(!ui.press(&world, [140.0, 20.0]).taken);
    assert!(
        !ui.take_events()
            .iter()
            .any(|event| matches!(event, UiEvent::ItemDropped { .. }))
    );
}
