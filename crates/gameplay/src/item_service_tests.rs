use axcenity_assets::{Assets, Cell, ColumnType, DataTable, data_table_path};
use axcenity_core::{ClassName, World};
use axcenity_script::{OutputKind, ScriptRuntime};

use super::*;

fn assets() -> Assets {
    let mut table = DataTable {
        kind: Some("items".into()),
        ..DataTable::default()
    };
    table.add_column("MaxStack", ColumnType::Integer).unwrap();
    table.add_column("Weight", ColumnType::Number).unwrap();
    let potion = table.add_row("heal", None);
    table
        .set_cell(&potion, "MaxStack", Cell::Integer(5))
        .unwrap();
    table
        .set_cell(&potion, "Weight", Cell::Number(0.5))
        .unwrap();
    let sword = table.add_row("sword", None);
    table
        .set_cell(&sword, "MaxStack", Cell::Integer(1))
        .unwrap();
    let assets = Assets::new(std::env::temp_dir().join("axcenity-item-service-tests"));
    assets.put_data_table(&data_table_path("loot"), table);
    assets
}

fn run(
    runtime: &mut ScriptRuntime,
    world: &mut World,
    class: ClassName,
    source: &str,
) -> Vec<String> {
    let script = world.create(class).unwrap();
    let parent = if class == ClassName::Script {
        world.server_script_service()
    } else {
        world.starter_player_scripts()
    };
    world.set_parent(script, Some(parent)).unwrap();
    runtime.start_script(world, script, "scripts/items.lua", source);
    runtime.fire_changes(world);
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            _ => format!("{:?}: {}", line.kind, line.text),
        })
        .collect()
}

#[test]
fn scripts_give_move_and_read_items_and_hear_changes() {
    let mut world = World::new();
    for name in ["Bag", "Chest"] {
        let id = world.create(ClassName::ItemContainer).unwrap();
        world.set_name(id, name).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
    }
    let mut runtime = crate::script_runtime();
    runtime.set_assets(assets());
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local Items = game:GetService("ItemService")
Items.Changed:Connect(function(container) print("changed", container.Name) end)
print(Items:Give(world.Bag, "loot:heal", 7, { Brand = "Ash" }))
print(Items:Give(world.Bag, "loot:gold"))
local items = Items:GetItems(world.Bag)
print(#items, items[1].Item, items[1].Count, items[2].Count, items[1].Attributes.Brand)
print(Items:Move(world.Bag, world.Chest, items[2].Id))
print(Items:Count(world.Chest, "loot:heal"), Items:Weight(world.Bag))
local half = Items:Split(world.Bag, items[1].Id, 2)
print(Items:GetItem(half).Count, Items:GetItem(half).Container.Name)
print(Items:Take(world.Bag, "loot:heal", 9))
print(pcall(function() Items:Give(world.Bag, "loot:heal", 0) end))
"#,
    );
    assert_eq!(lines[0], "true", "{lines:?}");
    assert_eq!(
        lines[1], "false the table loot has no item gold",
        "{lines:?}"
    );
    assert_eq!(lines[2], "2 loot:heal 5 2 Ash", "{lines:?}");
    assert_eq!(lines[3], "true", "{lines:?}");
    assert_eq!(lines[4], "2 2.5", "{lines:?}");
    assert_eq!(lines[5], "2 Bag", "{lines:?}");
    assert_eq!(lines[6], "false Bag has 5 loot:heal, not 9", "{lines:?}");
    assert!(
        lines[7].starts_with("false") && lines[7].contains("at least 1"),
        "{lines:?}"
    );
    // Changed fires once per container per round, on both sides (the
    // Script's handler is on the server side).
    assert!(lines[8..].contains(&"changed Bag".to_owned()), "{lines:?}");
    assert!(
        lines[8..].contains(&"changed Chest".to_owned()),
        "{lines:?}"
    );
    let given = runtime.system::<ItemService>().unwrap().ledger().given;
    assert_eq!(given["loot:heal"], 7);

    // A ClientScript reads but can't change.
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
local Items = game:GetService("ItemService")
print(#Items:GetItems(world.Bag), Items:Count(world.Chest, "loot:heal"))
print(pcall(function() Items:Give(world.Bag, "loot:heal") end))
"#,
    );
    assert_eq!(lines[0], "2 2", "{lines:?}");
    assert!(lines[1].contains("only works in a Script"), "{lines:?}");
}
