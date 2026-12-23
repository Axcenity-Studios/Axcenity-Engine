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

/// A Model named `name` at `x` holding an ItemContainer `name`, `Public`.
fn chest(world: &mut World, name: &str, x: f32) -> axcenity_core::InstanceId {
    use axcenity_core::{Value, Vector3};
    let model = world.create(ClassName::Model).unwrap();
    world.set_name(model, name).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let part = world.create(ClassName::Part).unwrap();
    world
        .set_property(part, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
        .unwrap();
    world.set_parent(part, Some(model)).unwrap();
    let container = world.create(ClassName::ItemContainer).unwrap();
    world.set_name(container, name).unwrap();
    world
        .set_property(container, "Public", Value::Bool(true))
        .unwrap();
    world.set_parent(container, Some(model)).unwrap();
    container
}

#[test]
fn a_players_requests_reach_their_own_and_near_public_containers_only() {
    use axcenity_core::Value;
    let mut world = World::new();
    let near = chest(&mut world, "Near", 6.0);
    let far = chest(&mut world, "Far", 40.0);
    let shelf = world.create(ClassName::ItemContainer).unwrap();
    world.set_name(shelf, "Shelf").unwrap();
    world.set_parent(shelf, Some(world.workspace())).unwrap();
    let mut runtime = crate::script_runtime();
    runtime.set_assets(assets());
    // The first step joins the player; their character stands at 0.
    runtime.step(&mut world, 0.0);
    let player = runtime.local_player().unwrap();
    let character = chest(&mut world, "Me", 0.0);
    let character = world.get(character).unwrap().parent().unwrap();
    world
        .set_property(player, "Character", Value::Instance(Some(character)))
        .unwrap();
    let bag = world.create(ClassName::ItemContainer).unwrap();
    world.set_name(bag, "Backpack").unwrap();
    world.set_parent(bag, Some(player)).unwrap();
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local Items = game:GetService("ItemService")
local me = game.Players:GetPlayers()[1]
print(Items:Give(me.Backpack, "loot:heal", 4))
print(Items:Give(world.Far.Far, "loot:sword"))
print(Items:Give(world.Shelf, "loot:sword"))
Items.RequestRefused:Connect(function(player, why) print("refused", player.Name, why) end)
print(pcall(function() Items:RequestSwap(world.Shelf, 1, 1) end))
"#,
    );
    assert_eq!(&lines[..3], ["true", "true", "true"], "{lines:?}");
    assert!(
        lines[3].starts_with("false") && lines[3].contains("a Script changes items itself"),
        "{lines:?}"
    );
    let heal = world.items().records(bag)[0].id.0;
    let sword = world.items().records(far)[0].id.0;
    let shelved = world.items().records(shelf)[0].id.0;
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        &format!(
            r#"
local Items = game:GetService("ItemService")
local bag = game.Players.LocalPlayer.Backpack
print(Items:RequestMove(bag, world.Near.Near, {heal}, 3))
Items:RequestMove(world.Far.Far, bag, {sword})
Items:RequestMove(world.Shelf, bag, {shelved})
Items:RequestSplit(bag, {heal}, 5)
"#
        ),
    );
    // Served as the next round's events fire.
    runtime.step(&mut world, 0.0);
    let mut lines = lines;
    lines.extend(
        runtime
            .take_output()
            .into_iter()
            .map(|line| line.text.replace('\t', " ")),
    );
    assert_eq!(lines[0], "true", "{lines:?}");
    assert_eq!(world.items().records(near)[0].count, 3);
    assert_eq!(world.items().records(bag)[0].count, 1);
    assert_eq!(world.items().records(far).len(), 1);
    assert_eq!(world.items().records(shelf).len(), 1);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Far is out of reach (40 studs away, 12 at most)")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.contains("Shelf isn't yours")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("a split takes 1 to 0 of the 1, not 5")),
        "{lines:?}"
    );
}

#[test]
fn a_request_with_the_wrong_arguments_is_no_request() {
    use axcenity_script::RemoteValue;
    let mut world = World::new();
    let a = world.create(ClassName::ItemContainer).unwrap();
    let read = |name: &str, args: &[RemoteValue]| {
        crate::item_requests::ItemRequest::from_message(name, a, args).is_some()
    };
    assert!(read(
        "ItemService.Move",
        &[RemoteValue::Instance(a), RemoteValue::Integer(3)]
    ));
    assert!(!read("ItemService.Move", &[RemoteValue::Integer(3)]));
    assert!(!read(
        "ItemService.Move",
        &[RemoteValue::Instance(a), RemoteValue::Integer(0)]
    ));
    assert!(!read(
        "ItemService.Move",
        &[
            RemoteValue::Instance(a),
            RemoteValue::Integer(3),
            RemoteValue::Number(0.5)
        ]
    ));
    assert!(!read("ItemService.Split", &[RemoteValue::Integer(3)]));
    assert!(!read(
        "ItemService.Swap",
        &[RemoteValue::Integer(-1), RemoteValue::Integer(2)]
    ));
    assert!(!read("ItemService.Destroy", &[]));
}

/// A game whose PlayerSetup has a Backpack kept with the player, saving in
/// `folder`, after its player joined and its Script ran.
fn kept_game(folder: &std::path::Path) -> (World, axcenity_script::ScriptRuntime, Vec<String>) {
    use axcenity_core::Value;
    let mut world = World::new();
    let backpack = world.create(ClassName::ItemContainer).unwrap();
    world.set_name(backpack, "Backpack").unwrap();
    world
        .set_property(backpack, "SaveWithPlayer", Value::Bool(true))
        .unwrap();
    world
        .set_parent(backpack, Some(world.starter_player()))
        .unwrap();
    let mut runtime = crate::script_runtime();
    runtime.set_assets(assets());
    runtime.set_save_folder(Some(folder.to_path_buf()));
    runtime.set_user_id(42.0);
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(
        &mut world,
        script,
        "scripts/kept.server.lua",
        r#"
local Items = game:GetService("ItemService")
game.Players.PlayerAdded:Connect(function(player)
    print("joined with", Items:Count(player.Backpack, "loot:heal"))
    local bank = Instance.new("ItemContainer")
    bank.Name = "Bank"
    bank.SaveWithPlayer = true
    bank.Parent = player
    Items:Give(bank, "loot:sword")
    print("bank", #Items:GetItems(bank))
    Items:Give(player.Backpack, "loot:heal", 2)
end)
"#,
    );
    runtime.step(&mut world, 0.0);
    runtime.step(&mut world, 0.0);
    let lines = runtime
        .take_output()
        .into_iter()
        .map(|line| line.text.replace('\t', " "))
        .collect();
    (world, runtime, lines)
}

#[test]
fn a_players_kept_containers_come_back_when_they_join_again() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-item-keeping-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    {
        let (world, runtime, lines) = kept_game(&folder);
        assert!(lines.contains(&"joined with 0".to_owned()), "{lines:?}");
        assert!(lines.contains(&"bank 1".to_owned()), "{lines:?}");
        let player = runtime.local_player().unwrap();
        let backpack = world.find_first_child(player, "Backpack").unwrap();
        assert_eq!(world.items().records(backpack)[0].count, 2);
        runtime.saves_mut().flush_players().unwrap();
    }
    // The same player again: the Backpack is back before PlayerAdded, and
    // the Bank before the Script's first Give to it.
    let (world, runtime, lines) = kept_game(&folder);
    assert!(lines.contains(&"joined with 2".to_owned()), "{lines:?}");
    assert!(lines.contains(&"bank 2".to_owned()), "{lines:?}");
    let player = runtime.local_player().unwrap();
    let backpack = world.find_first_child(player, "Backpack").unwrap();
    assert_eq!(world.items().records(backpack)[0].count, 4);
    let ledger = runtime.system::<ItemService>().unwrap().ledger();
    assert_eq!(ledger.restored["loot:heal"], 2);
    assert_eq!(ledger.restored["loot:sword"], 1);
    // New IDs from this world, none shared.
    let mut ids: Vec<_> = world
        .items()
        .containers()
        .into_iter()
        .flat_map(|c| {
            world
                .items()
                .records(c)
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>()
        })
        .collect();
    let all = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn items_drop_into_the_world_and_are_picked_up_again_with_nothing_made_or_lost() {
    let mut world = World::new();
    let bag = world.create(ClassName::ItemContainer).unwrap();
    world.set_name(bag, "Bag").unwrap();
    world.set_parent(bag, Some(world.workspace())).unwrap();
    let mut runtime = crate::script_runtime();
    runtime.set_assets(assets());
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local Items = game:GetService("ItemService")
Items:Give(world.Bag, "loot:heal", 3)
local id = Items:GetItems(world.Bag)[1].Id
local dropped = Items:Drop(world.Bag, id, 2, Vector3.new(0, 1, 5))
print(dropped.Name, dropped.Parent == world, #Items:GetItems(dropped.WorldItem), Items:Count(dropped.WorldItem, "loot:heal"))
print(dropped.Handle.Pickup.ActionText, dropped.Handle.Position.Z, dropped.WorldItem.Public)
print(Items:Count(world.Bag, "loot:heal"))
print(Items:Drop(world.Bag, id, 1))
print(Items:Drop(world.Bag, 999, 1, Vector3.new(0, 0, 0)))
print(Items:Pickup(dropped, world.Bag))
print(Items:Count(world.Bag, "loot:heal"), world:FindFirstChild("heal"))
print(Items:Pickup(world.Bag, world.Bag))
"#,
    );
    assert_eq!(lines[0], "heal true 1 2", "{lines:?}");
    assert_eq!(lines[1], "Pick up 5 true", "{lines:?}");
    assert_eq!(lines[2], "1", "{lines:?}");
    assert!(
        lines[3].starts_with("nil") && lines[3].contains("needs a container in a Player"),
        "{lines:?}"
    );
    assert_eq!(lines[4], "nil Bag has no item 999", "{lines:?}");
    assert_eq!(lines[5], "true", "{lines:?}");
    assert_eq!(lines[6], "3 nil", "{lines:?}");
    assert!(
        lines[7].contains("isn't an item lying in the world"),
        "{lines:?}"
    );
    // Nothing left lying about, and the books balance.
    assert_eq!(
        world
            .get(world.workspace())
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| world.get(id).unwrap().class() == ClassName::Model)
            .count(),
        0
    );
    let ledger = runtime.system::<ItemService>().unwrap().ledger();
    assert_eq!(
        world.items().totals()["loot:heal"],
        ledger.given["loot:heal"]
    );
}

#[test]
fn a_player_drops_from_their_bag_and_picks_up_by_the_prompt_or_a_request_in_reach() {
    use axcenity_core::Value;
    let mut world = World::new();
    let mut runtime = crate::script_runtime();
    runtime.set_assets(assets());
    runtime.step(&mut world, 0.0);
    let player = runtime.local_player().unwrap();
    let character = chest(&mut world, "Me", 0.0);
    let character = world.get(character).unwrap().parent().unwrap();
    world
        .set_property(player, "Character", Value::Instance(Some(character)))
        .unwrap();
    let bag = world.create(ClassName::ItemContainer).unwrap();
    world.set_name(bag, "Backpack").unwrap();
    world.set_parent(bag, Some(player)).unwrap();
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local Items = game:GetService("ItemService")
local me = game.Players:GetPlayers()[1]
Items:Give(me.Backpack, "loot:heal", 4)
Items:Drop(me.Backpack, Items:GetItems(me.Backpack)[1].Id, 1, Vector3.new(40, 0, 0))
Items.RequestRefused:Connect(function(player, why) print("refused", why) end)
"#,
    );
    let heal = world.items().records(bag)[0].id.0;
    let far = world.find_first_child(world.workspace(), "heal").unwrap();
    // The player drops 2 ahead of their character (3 studs), then asks to
    // pick up the far one and the near one.
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        &format!(
            r#"
local Items = game:GetService("ItemService")
local bag = game.Players.LocalPlayer.Backpack
print(Items:RequestDrop(bag, {heal}, 2))
"#
        ),
    );
    assert_eq!(lines, ["true"]);
    runtime.step(&mut world, 0.0);
    assert_eq!(world.items().records(bag)[0].count, 1);
    let near = world
        .get(world.workspace())
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| id != far && world.get(id).unwrap().name() == "heal")
        .expect("dropped ahead of the character");
    let handle = world.find_first_child(near, "Handle").unwrap();
    let at = world
        .get(handle)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    assert!((at.z + 3.0).abs() < 1e-4 && at.x.abs() < 1e-4, "{at:?}");
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
local Items = game:GetService("ItemService")
for _, item in world:GetChildren() do
    if item.Name == "heal" then Items:RequestPickup(item) end
end
"#,
    );
    runtime.step(&mut world, 0.0);
    let mut lines = lines;
    lines.extend(
        runtime
            .take_output()
            .into_iter()
            .map(|l| l.text.replace('\t', " ")),
    );
    assert_eq!(world.items().records(bag)[0].count, 3, "{lines:?}");
    assert!(!world.contains(near));
    assert!(world.contains(far));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("WorldItem is out of reach (40 studs away")),
        "{lines:?}"
    );

    // A world item's Pickup prompt picks it up for the player.
    let left = world.items().records(bag)[0].id;
    let near = crate::world_items::drop(
        &mut world,
        &assets(),
        bag,
        left,
        Some(1),
        axcenity_core::Vector3::new(2.0, 0.0, 0.0),
    )
    .unwrap();
    assert_eq!(world.items().records(bag)[0].count, 2);
    let prompt = world
        .find_first_child(world.find_first_child(near, "Handle").unwrap(), "Pickup")
        .unwrap();
    let system = runtime.system::<ItemService>().unwrap().clone();
    let input = runtime.prompt_input();
    axcenity_script::GameSystem::prompt_triggered(
        &system,
        &mut runtime,
        &mut world,
        prompt,
        &input,
    );
    assert_eq!(world.items().records(bag)[0].count, 3);
    assert!(!world.contains(near));
}

/// The `gear` table: a sword (MainHand, Strength +5, a Tool in hand) and
/// a crown (Head, Strength +2, needs Level 5).
fn gear_assets() -> Assets {
    let assets = assets();
    let mut table = DataTable {
        kind: Some("items".into()),
        ..DataTable::default()
    };
    table.add_column("EquipSlot", ColumnType::String).unwrap();
    table.add_column("Requires", ColumnType::String).unwrap();
    table
        .add_column("Stat.Strength", ColumnType::Number)
        .unwrap();
    for (key, slot, strength, requires) in [
        ("sword", "MainHand", 5.0, ""),
        (
            "crown",
            "Head",
            2.0,
            r#"{ "attribute": "Level", "atLeast": 5 }"#,
        ),
    ] {
        let row = table.add_row(key, None);
        table
            .set_cell(&row, "EquipSlot", Cell::Text(slot.into()))
            .unwrap();
        table
            .set_cell(&row, "Requires", Cell::Text(requires.into()))
            .unwrap();
        table
            .set_cell(&row, "Stat.Strength", Cell::Number(strength))
            .unwrap();
    }
    assets.put_data_table(&data_table_path("gear"), table);
    assets
}

#[test]
fn equipped_items_raise_their_wearers_stats_and_put_tools_in_hand() {
    use axcenity_core::Value;
    let mut world = World::new();
    let mut runtime = crate::script_runtime();
    runtime.set_assets(gear_assets());
    runtime.step(&mut world, 0.0);
    let player = runtime.local_player().unwrap();
    let new_character = |world: &mut World| {
        let character = chest(world, "Me", 0.0);
        let character = world.get(character).unwrap().parent().unwrap();
        let inventory = world.create(ClassName::Inventory).unwrap();
        world.set_parent(inventory, Some(character)).unwrap();
        world
            .set_attribute(character, "Strength", Some(Value::Number(10.0)))
            .unwrap();
        world
            .set_property(player, "Character", Value::Instance(Some(character)))
            .unwrap();
        (character, inventory)
    };
    let (character, inventory) = new_character(&mut world);
    let template = world.create(ClassName::Tool).unwrap();
    world.set_name(template, "Sword").unwrap();
    world
        .set_property(template, "Item", Value::String("gear:sword".into()))
        .unwrap();
    let handle = world.create(ClassName::Part).unwrap();
    world.set_name(handle, "Handle").unwrap();
    world.set_parent(handle, Some(template)).unwrap();
    world
        .set_parent(template, Some(world.replicated_storage()))
        .unwrap();
    for (name, slots) in [("Backpack", ""), ("Equipment", "Head,MainHand")] {
        let id = world.create(ClassName::ItemContainer).unwrap();
        world.set_name(id, name).unwrap();
        world
            .set_property(id, "EquipmentSlots", Value::String(slots.into()))
            .unwrap();
        world.set_parent(id, Some(player)).unwrap();
    }
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local Items = game:GetService("ItemService")
local me = game.Players:GetPlayers()[1]
Items:Give(me.Backpack, "gear:sword")
Items:Give(me.Backpack, "gear:crown")
local items = Items:GetItems(me.Backpack)
print(Items:Equip(me.Backpack, me.Equipment, items[1].Id))
print(Items:Equip(me.Backpack, me.Equipment, items[2].Id))
print(Items:GetEquipped(me.Equipment, "MainHand").Item, Items:GetEquipped(me.Equipment, "Head"))
"#,
    );
    assert_eq!(lines[0], "true", "{lines:?}");
    assert!(
        lines[1].starts_with("false Me doesn't meet gear:crown's Requires"),
        "{lines:?}"
    );
    assert_eq!(lines[2], "gear:sword nil", "{lines:?}");
    runtime.step(&mut world, 0.0);
    let strength = |world: &World, model| {
        world
            .get(model)
            .unwrap()
            .attribute("Strength")
            .and_then(Value::as_number)
    };
    assert_eq!(strength(&world, character), Some(15.0));
    let held = axcenity_core::tool::equipped(&world, inventory).expect("a sword in hand");
    assert_eq!(world.get(held).unwrap().name(), "Sword");
    assert_eq!(
        world.get(held).unwrap().property("CanBeDropped"),
        Some(&Value::Bool(false))
    );

    // From the player's device: the crown, once they're level 5.
    world
        .set_attribute(character, "Level", Some(Value::Number(5.0)))
        .unwrap();
    let crown = world
        .items()
        .records(world.find_first_child(player, "Backpack").unwrap())[0]
        .id
        .0;
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        &format!(
            r#"
local Items = game:GetService("ItemService")
local me = game.Players.LocalPlayer
print(Items:RequestEquip(me.Backpack, me.Equipment, {crown}))
print(Items:RequestMove(me.Backpack, me.Equipment, 1))
"#
        ),
    );
    assert_eq!(lines, ["true", "true"]);
    runtime.step(&mut world, 0.0);
    assert_eq!(strength(&world, character), Some(17.0));

    // A new character wears them too; the old one's modifiers went with it.
    let (character, inventory) = new_character(&mut world);
    runtime.step(&mut world, 0.0);
    assert_eq!(strength(&world, character), Some(17.0));
    assert!(axcenity_core::tool::equipped(&world, inventory).is_some());

    // Unequipping the sword takes its bonus and its Tool away.
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
local Items = game:GetService("ItemService")
local me = game.Players.LocalPlayer
print(Items:RequestUnequip(me.Equipment, "MainHand", me.Backpack))
"#,
    );
    assert_eq!(lines, ["true"]);
    runtime.step(&mut world, 0.0);
    assert_eq!(strength(&world, character), Some(12.0));
    assert!(axcenity_core::tool::equipped(&world, inventory).is_none());
    assert!(crate::tool::items(&world, inventory).is_empty());
}

#[test]
fn starting_items_fill_containers_and_a_script_opens_a_container_for_a_player() {
    use axcenity_core::Value;
    let mut world = World::new();
    // A Backpack in PlayerSetup with a starter kit, and a stash far away.
    let kit = world.create(ClassName::ItemContainer).unwrap();
    world.set_name(kit, "Backpack").unwrap();
    world
        .set_property(
            kit,
            "StartingItems",
            Value::String("loot:sword, loot:heal*2".into()),
        )
        .unwrap();
    world.set_parent(kit, Some(world.starter_player())).unwrap();
    let stash = chest(&mut world, "Stash", 300.0);
    world
        .set_property(stash, "Public", Value::Bool(false))
        .unwrap();
    world
        .set_property(
            stash,
            "StartingItems",
            Value::String("loot:heal*4, loot:gold".into()),
        )
        .unwrap();
    let mut runtime = crate::script_runtime();
    runtime.set_assets(assets());
    // The stash has what it could be given before the Script runs.
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local Items = game:GetService("ItemService")
print(Items:Count(world.Stash.Stash, "loot:heal"))
print(Items:Give(world.Stash.Stash, "loot:heal"))
print(Items:Count(world.Stash.Stash, "loot:heal"))
Items.RequestRefused:Connect(function(player, why) print("refused", why) end)
"#,
    );
    assert_eq!(
        lines[0], "Warning: Stash's StartingItems: the table loot has no item gold",
        "{lines:?}"
    );
    assert_eq!(lines[1..4], ["4", "true", "5"], "{lines:?}");
    runtime.step(&mut world, 0.0);
    let player = runtime.local_player().unwrap();
    let bag = world.find_first_child(player, "Backpack").expect("copied");
    assert_eq!(crate::items::count(&world, bag, "loot:heal"), 2);
    assert_eq!(crate::items::count(&world, bag, "loot:sword"), 1);

    // Out of reach and not Public, until a Script opens it for them.
    let heal = world.items().records(stash)[0].id.0;
    let ask = format!(
        r#"
local Items = game:GetService("ItemService")
print(Items:RequestMove(world.Stash.Stash, game.Players.LocalPlayer.Backpack, {heal}, 1))
"#
    );
    let mut lines = run(&mut runtime, &mut world, ClassName::LocalScript, &ask);
    runtime.step(&mut world, 0.0);
    lines.extend(
        runtime
            .take_output()
            .into_iter()
            .map(|l| l.text.replace('\t', " ")),
    );
    assert!(
        lines.iter().any(|l| l == "refused Stash isn't yours"),
        "{lines:?}"
    );
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local Items = game:GetService("ItemService")
Items:OpenFor(game.Players:GetPlayers()[1], world.Stash.Stash)
print(pcall(function() Items:OpenFor(world.Stash, world.Stash.Stash) end))
"#,
    );
    assert!(lines[0].contains("a player is a Player"), "{lines:?}");
    run(&mut runtime, &mut world, ClassName::LocalScript, &ask);
    runtime.step(&mut world, 0.0);
    assert_eq!(crate::items::count(&world, bag, "loot:heal"), 3);
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local Items = game:GetService("ItemService")
print(Items:CloseFor(game.Players:GetPlayers()[1], world.Stash.Stash))
print(Items:CloseFor(game.Players:GetPlayers()[1], world.Stash.Stash))
"#,
    );
    assert_eq!(lines, ["true", "false"]);
    assert!(!world.items().is_open_for(stash, player));
}
