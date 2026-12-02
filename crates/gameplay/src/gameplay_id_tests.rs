use axcenity_core::ClassName;
use axcenity_script::OutputKind;

use super::*;

fn chest(world: &mut World, name: &str, id: &str) -> InstanceId {
    let chest = world.create(ClassName::Model).unwrap();
    world.set_name(chest, name).unwrap();
    world.set_parent(chest, Some(world.workspace())).unwrap();
    world
        .set_attribute(chest, GAMEPLAY_ID, Some(Value::String(id.to_owned())))
        .unwrap();
    chest
}

#[test]
fn ids_are_found_and_found_again_after_changes() {
    let mut world = World::new();
    let mut index = IdIndex::default();
    let gold = chest(&mut world, "Gold", "chest.gold");
    chest(&mut world, "Iron", "chest.iron");
    assert_eq!(index.find(&world, "chest.gold"), Some(gold));
    assert_eq!(index.find(&world, "chest.gold"), Some(gold));
    assert_eq!(index.find(&world, "chest.none"), None);

    // Out of the game: not found; back in: found.
    world.set_parent(gold, None).unwrap();
    assert_eq!(index.find(&world, "chest.gold"), None);
    world.set_parent(gold, Some(world.workspace())).unwrap();
    assert_eq!(index.find(&world, "chest.gold"), Some(gold));

    // Its ID given to another: the other is found.
    world.set_attribute(gold, GAMEPLAY_ID, None).unwrap();
    let silver = chest(&mut world, "Silver", "chest.gold");
    assert_eq!(index.find(&world, "chest.gold"), Some(silver));
    assert_eq!(gameplay_id(&world, gold), None);

    // A number isn't an ID.
    world
        .set_attribute(silver, GAMEPLAY_ID, Some(Value::Number(7.0)))
        .unwrap();
    assert_eq!(index.find(&world, "chest.gold"), None);
}

#[test]
fn scripts_find_instances_by_id_on_both_sides() {
    let mut world = World::new();
    chest(&mut world, "Gold", "chest.gold");
    let mut runtime = crate::script_runtime();
    for class in [ClassName::Script, ClassName::LocalScript] {
        let script = world.create(class).unwrap();
        let parent = if class == ClassName::Script {
            world.server_script_service()
        } else {
            world.starter_player_scripts()
        };
        world.set_parent(script, Some(parent)).unwrap();
        runtime.start_script(
            &mut world,
            script,
            "scripts/ids.lua",
            r#"
local gameplay = game:GetService("GameplayService")
print(gameplay:FindById("chest.gold").Name, gameplay:FindById("chest.none"))
print(pcall(function() gameplay:FindById(7) end))
"#,
        );
        let lines: Vec<String> = runtime
            .take_output()
            .into_iter()
            .map(|line| match line.kind {
                OutputKind::Print => line.text.replace('\t', " "),
                _ => format!("{:?}: {}", line.kind, line.text),
            })
            .collect();
        assert_eq!(lines[0], "Gold nil", "{lines:?}");
        assert!(
            lines[1].starts_with("false") && lines[1].contains("a gameplay ID is a string"),
            "{lines:?}"
        );
    }
}
