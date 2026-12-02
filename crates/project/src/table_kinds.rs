//! Kinds of data table (feature expansion AE-01.1): a table that says
//! `"kind": "factions"` (or `abilities`, `effects`) in its file has the
//! shape that kind needs, and this module checks it. The Data Table tab
//! makes new tables of a kind with [`new_table`], and Asset Check reports
//! what [`check`] finds. A table with no kind can have any shape; in any
//! table, a `condition` column's cells must read as conditions.
//!
//! The checks read the classes' properties from `core::schema` (ADR-0059)
//! and conditions' format from `assets::condition`, so they need no game.
//! Kinds for items, recipes, loot, shops and stats come with the
//! subphases that read them (`docs/research/feature-expansion/ae-01-gameplay.md`).

use axcenity_assets::condition::{Condition, RELATION_NAMES, Relation};
use axcenity_assets::{AssetType, Cell, Column, ColumnType, DataTable};
use axcenity_core::schema::{self, PropertyInfo};
use axcenity_core::{ClassName, Value};

/// One kind of table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableKind {
    /// What the file says: `"factions"`.
    pub name: &'static str,
    /// What the Data Table tab calls it.
    pub label: &'static str,
    /// What its rows are, for the tab's menu.
    pub description: &'static str,
}

/// Every kind, in the Data Table tab's order.
pub const TABLE_KINDS: &[TableKind] = &[
    TableKind {
        name: "factions",
        label: "Factions",
        description: "A row per faction, a column per other faction: Friendly, Neutral or Hostile. FactionService reads the table named factions.",
    },
    TableKind {
        name: "abilities",
        label: "Abilities",
        description: "A row per ability; columns named after Ability properties set them (DataService:CreateAbility).",
    },
    TableKind {
        name: "effects",
        label: "Effects",
        description: "A row per effect; columns named after Effect properties set them (DataService:CreateEffect).",
    },
    TableKind {
        name: "items",
        label: "Items",
        description: "A row per item, named \"table:key\": how many stack, weight, icon, equipment slot, Stat.<name> bonuses; other columns are the item's own values.",
    },
];

/// The kind named `name`.
pub fn table_kind(name: &str) -> Option<&'static TableKind> {
    TABLE_KINDS.iter().find(|kind| kind.name == name)
}

/// Something a table gets wrong, at a row or column when it's about one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableProblem {
    pub row: Option<String>,
    pub column: Option<String>,
    pub message: String,
}

impl TableProblem {
    fn table(message: String) -> Self {
        TableProblem {
            row: None,
            column: None,
            message,
        }
    }

    fn column(column: &str, message: String) -> Self {
        TableProblem {
            row: None,
            column: Some(column.to_owned()),
            message,
        }
    }

    fn cell(row: &str, column: &str, message: String) -> Self {
        TableProblem {
            row: Some(row.to_owned()),
            column: Some(column.to_owned()),
            message,
        }
    }
}

/// A new, empty table of the kind `name`, with the columns it usually
/// has. `None` for a name that isn't a kind.
pub fn new_table(name: &str) -> Option<DataTable> {
    let kind = table_kind(name)?;
    let column = |name: &str, kind: ColumnType| Column {
        name: name.to_owned(),
        kind,
    };
    let columns = match kind.name {
        // A column per faction comes with each row the developer adds.
        "factions" => Vec::new(),
        "abilities" => vec![
            column("Cooldown", ColumnType::Number),
            column("CostAttribute", ColumnType::String),
            column("CostAmount", ColumnType::Number),
            column("Duration", ColumnType::Number),
            column("BlockedByTags", ColumnType::String),
            column("Requires", ColumnType::Condition),
            column("GrantsTags", ColumnType::String),
        ],
        "items" => vec![
            column("DisplayName", ColumnType::String),
            column("Category", ColumnType::String),
            column("Rarity", ColumnType::String),
            column("MaxStack", ColumnType::Integer),
            column("Weight", ColumnType::Number),
            column(
                "Icon",
                ColumnType::Asset {
                    asset: AssetType::Texture,
                },
            ),
            column("EquipSlot", ColumnType::String),
        ],
        _ => vec![
            column("Attribute", ColumnType::String),
            enum_column("Operation"),
            column("Amount", ColumnType::Number),
            column("Duration", ColumnType::Number),
            column("Period", ColumnType::Number),
            enum_column("StackPolicy"),
            column("MaxStacks", ColumnType::Integer),
            column("GrantsTags", ColumnType::String),
        ],
    };
    Some(DataTable {
        kind: Some(kind.name.to_owned()),
        columns,
        rows: Vec::new(),
    })
}

/// An Effect property's enum as a column of its items.
fn enum_column(name: &str) -> Column {
    let options = schema::property(ClassName::Effect, name)
        .and_then(|info| info.enum_items)
        .unwrap_or_default()
        .iter()
        .map(|item| (*item).to_owned())
        .collect();
    Column {
        name: name.to_owned(),
        kind: ColumnType::Enum { options },
    }
}

/// What `table` gets wrong for its kind, and any condition cell that
/// can't be read. Empty when it's right.
pub fn check(table: &DataTable) -> Vec<TableProblem> {
    let mut problems = Vec::new();
    for column in &table.columns {
        if column.kind == ColumnType::Condition {
            check_conditions(table, column, &mut problems);
        }
    }
    let Some(name) = &table.kind else {
        return problems;
    };
    match table_kind(name).map(|kind| kind.name) {
        Some("factions") => check_factions(table, &mut problems),
        Some("abilities") => check_properties(table, ClassName::Ability, &mut problems),
        Some("effects") => check_properties(table, ClassName::Effect, &mut problems),
        Some("items") => check_items(table, &mut problems),
        _ => {
            let names: Vec<&str> = TABLE_KINDS.iter().map(|kind| kind.name).collect();
            problems.push(TableProblem::table(format!(
                "`{name}` isn't a kind of table; the kinds are {}",
                names.join(", ")
            )));
        }
    }
    problems
}

fn check_conditions(table: &DataTable, column: &Column, problems: &mut Vec<TableProblem>) {
    for row in &table.rows {
        let Cell::Text(text) = row.cell(column) else {
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }
        if let Err(why) = Condition::parse(&text) {
            problems.push(TableProblem::cell(
                &row.key,
                &column.name,
                format!("the condition can't be read: {why}"),
            ));
        }
    }
}

/// Each column names another faction (a row), and each cell is a
/// relation or empty.
fn check_factions(table: &DataTable, problems: &mut Vec<TableProblem>) {
    for column in &table.columns {
        match &column.kind {
            ColumnType::Enum { .. } | ColumnType::String => {}
            other => {
                problems.push(TableProblem::column(
                    &column.name,
                    format!(
                        "a factions table's columns are Enum ({RELATION_NAMES}), not {}",
                        other.label()
                    ),
                ));
                continue;
            }
        }
        if table.row(&column.name).is_none() {
            problems.push(TableProblem::column(
                &column.name,
                format!("no row is the faction {}", column.name),
            ));
        }
        for row in &table.rows {
            let Cell::Text(text) = row.cell(column) else {
                continue;
            };
            if !text.is_empty() && Relation::from_name(&text).is_none() {
                problems.push(TableProblem::cell(
                    &row.key,
                    &column.name,
                    format!("{text} isn't {RELATION_NAMES}"),
                ));
            }
        }
    }
}

/// A column named after one of `class`'s properties holds what the
/// property does. Other columns become attributes, so any shape is fine.
fn check_properties(table: &DataTable, class: ClassName, problems: &mut Vec<TableProblem>) {
    for column in &table.columns {
        let Some(info) = schema::property(class, &column.name) else {
            continue;
        };
        if let Some(why) = mismatch(&info, &column.kind) {
            problems.push(TableProblem::column(
                &column.name,
                format!("{class}.{} {why}", column.name),
            ));
        }
        // `Requires` is a condition even in a String column.
        if class == ClassName::Ability
            && column.name == "Requires"
            && column.kind == ColumnType::String
        {
            check_conditions(table, column, problems);
        }
    }
}

/// The columns an `items` table knows, and the types they must be.
const ITEM_COLUMNS: &[(&str, &[&str])] = &[
    ("DisplayName", &["String"]),
    ("Category", &["String"]),
    ("Rarity", &["String", "Enum"]),
    ("MaxStack", &["Integer"]),
    ("Weight", &["Number", "Integer"]),
    ("Icon", &["Asset"]),
    ("Durability", &["Number", "Integer"]),
    ("EquipSlot", &["String", "Enum"]),
    ("Tool", &["Asset"]),
    ("Requires", &["Condition", "String"]),
];

/// An `items` table (AE-01.2): its known columns have their types, stacks
/// hold at least one, weights aren't negative, equipment doesn't stack,
/// `Stat.<name>` bonuses are numbers and `Requires` reads.
fn check_items(table: &DataTable, problems: &mut Vec<TableProblem>) {
    for column in &table.columns {
        let label = column.kind.label();
        let kind_name = match &column.kind {
            ColumnType::Asset { .. } => "Asset",
            ColumnType::Enum { .. } => "Enum",
            _ => label.as_str(),
        };
        if let Some((_, types)) = ITEM_COLUMNS.iter().find(|(name, _)| *name == column.name) {
            if !types.contains(&kind_name) {
                problems.push(TableProblem::column(
                    &column.name,
                    format!(
                        "an items table's {} column is {}, not {label}",
                        column.name,
                        types.join(" or ")
                    ),
                ));
            }
        } else if column.name.starts_with("Stat.")
            && !matches!(column.kind, ColumnType::Number | ColumnType::Integer)
        {
            problems.push(TableProblem::column(
                &column.name,
                format!(
                    "{} is a bonus to a stat: a Number, not {label}",
                    column.name
                ),
            ));
        }
        if column.name == "Requires" && column.kind == ColumnType::String {
            check_conditions(table, column, problems);
        }
    }
    // A cell left empty takes the kind's default (MaxStack 1), not the
    // column's 0.
    let number = |row: &axcenity_assets::Row, name: &str| -> Option<f64> {
        table.column(name)?;
        match row.cells.get(name)? {
            Cell::Number(n) => Some(*n),
            Cell::Integer(n) => Some(*n as f64),
            _ => None,
        }
    };
    for row in &table.rows {
        let stack = number(row, "MaxStack");
        if stack.is_some_and(|n| n < 1.0) {
            problems.push(TableProblem::cell(
                &row.key,
                "MaxStack",
                "MaxStack is at least 1 (1: each one is its own)".to_owned(),
            ));
        }
        if number(row, "Weight").is_some_and(|n| n < 0.0) {
            problems.push(TableProblem::cell(
                &row.key,
                "Weight",
                "a weight can't be below 0".to_owned(),
            ));
        }
        let slot = table.column("EquipSlot").map(|column| row.cell(column));
        let equipment = matches!(&slot, Some(Cell::Text(text)) if !text.trim().is_empty());
        if equipment && stack.is_some_and(|n| n > 1.0) {
            problems.push(TableProblem::cell(
                &row.key,
                "MaxStack",
                "equipment doesn't stack: an item with an EquipSlot has MaxStack 1".to_owned(),
            ));
        }
    }
}

/// Why a column of `kind` can't set the property, if it can't.
fn mismatch(info: &PropertyInfo, kind: &ColumnType) -> Option<String> {
    let fits = match (&info.default, kind) {
        (Value::Number(_), ColumnType::Number | ColumnType::Integer) => true,
        (Value::Bool(_), ColumnType::Boolean) => true,
        (
            Value::String(_),
            ColumnType::String | ColumnType::Condition | ColumnType::Asset { .. },
        ) => true,
        (Value::EnumItem(_), ColumnType::Enum { options }) => {
            let items = info.enum_items.unwrap_or_default();
            if let Some(bad) = options
                .iter()
                .find(|option| !items.contains(&option.as_str()))
            {
                return Some(format!("has no item {bad}; it has {}", items.join(", ")));
            }
            true
        }
        (Value::EnumItem(_), ColumnType::String) => true,
        _ => false,
    };
    (!fits).then(|| format!("can't be set from a {} column", kind.label()))
}

#[cfg(test)]
#[path = "table_kinds_tests.rs"]
mod tests;
