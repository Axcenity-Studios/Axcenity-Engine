use super::*;
use axcenity_assets::Cell;

fn text(s: &str) -> Cell {
    Cell::Text(s.to_owned())
}

#[test]
fn new_tables_of_each_kind_check_clean_and_keep_their_kind() {
    for kind in TABLE_KINDS {
        let table = new_table(kind.name).unwrap();
        assert_eq!(table.kind.as_deref(), Some(kind.name));
        assert_eq!(check(&table), [], "{}", kind.name);
        let read = DataTable::from_json(&table.to_json()).unwrap();
        assert_eq!(read, table);
    }
    assert!(new_table("weapons").is_none());
    // An Effect table's enums are the schema's.
    let effects = new_table("effects").unwrap();
    assert_eq!(
        effects.column("StackPolicy").unwrap().kind,
        ColumnType::Enum {
            options: ["Refresh", "Extend", "Independent", "Strongest"]
                .map(str::to_owned)
                .to_vec()
        }
    );
}

#[test]
fn a_factions_table_names_its_factions_and_relations() {
    let mut table = new_table("factions").unwrap();
    let relation = ColumnType::Enum {
        options: ["Neutral", "Friendly", "Hostile"]
            .map(str::to_owned)
            .to_vec(),
    };
    table.add_column("Bandits", relation.clone()).unwrap();
    table.add_column("Pirates", ColumnType::String).unwrap();
    table.add_column("Gold", ColumnType::Number).unwrap();
    let town = table.add_row("Town", None);
    table.add_row("Bandits", None);
    table.set_cell(&town, "Bandits", text("Hostile")).unwrap();
    table.set_cell(&town, "Pirates", text("Angry")).unwrap();
    let messages: Vec<String> = check(&table).into_iter().map(|p| p.message).collect();
    assert_eq!(
        messages,
        [
            "no row is the faction Pirates",
            "Angry isn't Friendly, Neutral or Hostile",
            "a factions table's columns are Enum (Friendly, Neutral or Hostile), not Number",
        ]
    );
}

#[test]
fn property_columns_fit_their_properties_and_conditions_read() {
    let mut table = new_table("abilities").unwrap();
    table.add_column("Damage", ColumnType::Vector3).unwrap();
    table.add_column("Duration2", ColumnType::Boolean).unwrap();
    table.remove_column("Cooldown");
    table.add_column("Cooldown", ColumnType::Boolean).unwrap();
    let row = table.add_row("Fireball", None);
    table
        .set_cell(&row, "Requires", text(r#"{ "level": 5 }"#))
        .unwrap();
    let problems = check(&table);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert_eq!(
        problems[0],
        TableProblem {
            row: Some("Fireball".to_owned()),
            column: Some("Requires".to_owned()),
            message: "the condition can't be read: a condition needs one of all, any, not, \
                      tag, attribute, faction or relation; this one has level"
                .to_owned(),
        }
    );
    assert_eq!(
        problems[1].message,
        "Ability.Cooldown can't be set from a Boolean column"
    );

    let mut effects = new_table("effects").unwrap();
    effects.remove_column("Operation");
    let bad = ColumnType::Enum {
        options: vec!["Add".to_owned(), "Divide".to_owned()],
    };
    effects.add_column("Operation", bad).unwrap();
    assert_eq!(
        check(&effects)[0].message,
        "Effect.Operation has no item Divide; it has Add, Multiply, Override"
    );

    effects.kind = Some("weapons".to_owned());
    assert_eq!(
        check(&effects)[0].message,
        "`weapons` isn't a kind of table; the kinds are factions, abilities, effects"
    );
}

/// The gameplay-foundations sample's tables (one of each kind) check clean.
#[test]
fn the_sample_tables_of_each_kind_check_clean() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../samples/projects/gameplay-foundations/assets/data");
    for kind in TABLE_KINDS {
        let path = data.join(format!("{}.data.json", kind.name));
        let table = DataTable::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(table.kind.as_deref(), Some(kind.name));
        assert_eq!(check(&table), [], "{}", path.display());
    }
}
