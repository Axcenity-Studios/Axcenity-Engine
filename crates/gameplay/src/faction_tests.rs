use axcenity_assets::{Cell, ColumnType};
use axcenity_script::OutputKind;

use super::*;

/// Town regards Bandits as Hostile; Bandits' row says nothing of Town;
/// Guards' cell for Town is a word that isn't a relation.
fn table() -> DataTable {
    let mut table = DataTable::default();
    let relation = ColumnType::Enum {
        options: vec!["Neutral".into(), "Friendly".into(), "Hostile".into()],
    };
    table.add_column("Bandits", relation).unwrap();
    table.add_column("Town", ColumnType::String).unwrap();
    let town = table.add_row("Town", None);
    table
        .set_cell(&town, "Bandits", Cell::Text("Hostile".into()))
        .unwrap();
    table.add_row("Bandits", None);
    let guards = table.add_row("Guards", None);
    table
        .set_cell(&guards, "Town", Cell::Text("Angry".into()))
        .unwrap();
    table
}

fn assets() -> Assets {
    let assets = Assets::new(std::env::temp_dir().join("axcenity-faction-tests"));
    assets.put_data_table(&data_table_path(FACTIONS_TABLE), table());
    assets
}

#[test]
fn relations_come_from_changes_then_the_table_then_neutral() {
    let mut world = World::new();
    let table = table();
    let between = |world: &World, a, b| relation(world, Some(&table), a, b);
    assert_eq!(between(&world, "Town", "Bandits"), Ok(Relation::Hostile));
    // Not mirrored: Bandits' row has no cell for Town.
    assert_eq!(between(&world, "Bandits", "Town"), Ok(Relation::Neutral));
    assert_eq!(
        between(&world, "Bandits", "Bandits"),
        Ok(Relation::Friendly)
    );
    assert_eq!(between(&world, "Pirates", "Town"), Ok(Relation::Neutral));
    assert_eq!(
        between(&world, "Guards", "Town"),
        Err(
            "the factions table's row Guards says Angry in the column Town, not Friendly, \
             Neutral or Hostile"
                .to_owned()
        )
    );
    assert_eq!(
        relation(&world, None, "Town", "Bandits"),
        Ok(Relation::Neutral)
    );

    set_relation(&mut world, "Town", "Bandits", Relation::Friendly).unwrap();
    set_relation(&mut world, "Pirates", "Town", Relation::Hostile).unwrap();
    assert_eq!(between(&world, "Town", "Bandits"), Ok(Relation::Friendly));
    assert_eq!(between(&world, "Pirates", "Town"), Ok(Relation::Hostile));
    assert_eq!(between(&world, "Town", "Pirates"), Ok(Relation::Neutral));
    // Kept on Teams, so it replicates as an attribute.
    let teams = world.get(world.service(ClassName::Teams).unwrap()).unwrap();
    assert_eq!(
        teams.attribute(CHANGED_RELATIONS),
        Some(&Value::String(
            r#"{"Pirates":{"Town":"Hostile"},"Town":{"Bandits":"Friendly"}}"#.to_owned()
        ))
    );
}

#[test]
fn a_model_is_in_its_own_faction_else_its_players_teams() {
    let mut world = World::new();
    let character = world.create(ClassName::Model).unwrap();
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    assert_eq!(faction_of(&world, character), None);

    let team = world.create(ClassName::Team).unwrap();
    world
        .set_parent(team, Some(world.service(ClassName::Teams).unwrap()))
        .unwrap();
    world
        .set_property(team, "Faction", Value::String("Town".into()))
        .unwrap();
    let player = world.create(ClassName::Player).unwrap();
    world.set_parent(player, Some(world.players())).unwrap();
    world
        .set_property(player, "Team", Value::Instance(Some(team)))
        .unwrap();
    world
        .set_property(player, "Character", Value::Instance(Some(character)))
        .unwrap();
    assert_eq!(faction_of(&world, player).as_deref(), Some("Town"));
    assert_eq!(faction_of(&world, character).as_deref(), Some("Town"));

    world
        .set_attribute(character, "Faction", Some(Value::String("Bandits".into())))
        .unwrap();
    assert_eq!(faction_of(&world, character).as_deref(), Some("Bandits"));
}

#[test]
fn conditions_read_factions_and_relations() {
    use crate::condition::{Check, Condition, Facts};
    let mut world = World::new();
    let faction = |world: &mut World, name: &str| {
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        world
            .set_attribute(model, "Faction", Some(Value::String(name.into())))
            .unwrap();
        model
    };
    let guard = faction(&mut world, "Town");
    let thief = faction(&mut world, "Bandits");
    let assets = assets();
    let facts = Facts::with_assets(&world, &assets);
    let check = |text: &str, subject, other| {
        Condition::parse(text)
            .unwrap()
            .check_in(&facts, subject, other)
    };
    assert_eq!(check(r#"{ "faction": "Town" }"#, guard, None), Ok(()));
    assert_eq!(
        check(r#"{ "faction": "Town" }"#, thief, None),
        Err("its faction is Bandits, not Town".to_owned())
    );
    let hostile = r#"{ "relation": "Hostile" }"#;
    assert_eq!(check(hostile, guard, Some(thief)), Ok(()));
    assert_eq!(
        check(hostile, thief, Some(guard)),
        Err("it's Neutral toward Town, not Hostile".to_owned())
    );
    assert_eq!(
        check(
            r#"{ "relation": "Hostile", "toward": "Bandits" }"#,
            guard,
            None
        ),
        Ok(())
    );
    assert_eq!(
        check(
            r#"{ "relation": "Hostile", "not": true }"#,
            guard,
            Some(thief)
        ),
        Err("it's Hostile toward the other".to_owned())
    );
    assert_eq!(
        Condition::parse(r#"{ "relation": "Angry" }"#).unwrap_err(),
        r#"`relation` is Friendly, Neutral or Hostile, not "Angry""#
    );
}

fn run(runtime: &mut ScriptRuntime, world: &mut World, class: ClassName, source: &str) {
    let script = world.create(class).unwrap();
    let parent = if class == ClassName::Script {
        world.server_script_service()
    } else {
        world.starter_player_scripts()
    };
    world.set_parent(script, Some(parent)).unwrap();
    runtime.start_script(world, script, "scripts/factions.lua", source);
}

use axcenity_script::ScriptRuntime;

fn output(runtime: &mut ScriptRuntime) -> Vec<String> {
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
fn scripts_read_relations_and_only_scripts_change_them() {
    let mut world = World::new();
    let model = world.create(ClassName::Model).unwrap();
    world.set_name(model, "Thief").unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    world
        .set_attribute(model, "Faction", Some(Value::String("Bandits".into())))
        .unwrap();
    let mut runtime = crate::script_runtime();
    runtime.set_assets(assets());
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local factions = game:GetService("FactionService")
print(factions:GetFaction(world.Thief), factions:GetRelation("Town", world.Thief))
factions:SetRelation("Town", "Bandits", "Friendly")
print(factions:GetRelation("Town", "Bandits"), factions:GetRelation(world, "Town"))
print(pcall(function() factions:SetRelation("Town", "Bandits", "Angry") end))
"#,
    );
    let lines = output(&mut runtime);
    assert_eq!(lines[0], "Bandits Hostile");
    assert_eq!(lines[1], "Friendly nil");
    assert!(
        lines[2].starts_with("false") && lines[2].contains("not Angry"),
        "{lines:?}"
    );

    run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        r#"
local factions = game:GetService("FactionService")
print(factions:GetRelation("Town", "Bandits"))
print(pcall(function() factions:SetRelation("Town", "Bandits", "Hostile") end))
"#,
    );
    let lines = output(&mut runtime);
    assert_eq!(lines[0], "Friendly", "{lines:?}");
    assert!(
        lines[1].starts_with("false") && lines[1].contains("only works in a Script"),
        "{lines:?}"
    );
}
