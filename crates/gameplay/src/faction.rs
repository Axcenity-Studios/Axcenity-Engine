//! Factions (feature expansion AE-01.1): who is friendly, neutral or
//! hostile to whom, for team rules, AI targets and conditions.
//!
//! - The project's `factions` data table (`assets/data/factions.data.json`)
//!   has a row per faction and a column per other faction, each cell
//!   `Friendly`, `Neutral` or `Hostile`: how the row's faction regards the
//!   column's. A missing row, column or cell is Neutral, and a faction is
//!   Friendly to itself.
//! - A Model's faction is its `Faction` attribute, else its Player's Team's
//!   `Faction` property. A Player's is its Team's.
//! - `FactionService:SetRelation` (Scripts only) changes how one faction
//!   regards another while the game runs. The changes are kept as JSON in
//!   the Teams service's `FactionRelations` attribute, so they replicate
//!   like any attribute and win over the table.
//!
//! No Lua here but the service at the end; [`relation`] and [`faction_of`]
//! are plain World functions.

use std::sync::Arc;

use axcenity_assets::{Assets, DataTable, data_table_path};
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_script::system::{self, type_name};
use axcenity_script::{GameSystem, LuaInstance, Side, lent_world, lent_world_mut};
use mlua::{FromLua, IntoLua, Lua, MetaMethod, UserData, UserDataMethods};
use serde_json::{Map, Value as Json};

/// The data table that holds the relations.
pub const FACTIONS_TABLE: &str = "factions";

/// The Teams attribute that holds relations changed while the game runs.
pub const CHANGED_RELATIONS: &str = "FactionRelations";

/// How one faction regards another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Friendly,
    Neutral,
    Hostile,
}

impl Relation {
    pub const ALL: [Relation; 3] = [Relation::Friendly, Relation::Neutral, Relation::Hostile];

    pub fn name(self) -> &'static str {
        match self {
            Relation::Friendly => "Friendly",
            Relation::Neutral => "Neutral",
            Relation::Hostile => "Hostile",
        }
    }

    pub fn from_name(name: &str) -> Option<Relation> {
        Relation::ALL.into_iter().find(|r| r.name() == name)
    }
}

/// "Friendly, Neutral or Hostile", for errors.
const NAMES: &str = "Friendly, Neutral or Hostile";

/// The faction `id` is in: its `Faction` attribute, else its Player's
/// (or, for a Player, its own) Team's `Faction`. `None` for none.
pub fn faction_of(world: &World, id: InstanceId) -> Option<String> {
    let instance = world.get(id)?;
    if let Some(Value::String(faction)) = instance.attribute("Faction")
        && !faction.is_empty()
    {
        return Some(faction.clone());
    }
    let player = if instance.class() == ClassName::Player {
        id
    } else {
        system::player_of(world, id)?
    };
    let Some(Value::Instance(Some(team))) = world.get(player)?.property("Team") else {
        return None;
    };
    match world.get(*team)?.property("Faction") {
        Some(Value::String(faction)) if !faction.is_empty() => Some(faction.clone()),
        _ => None,
    }
}

/// The project's factions table: `None` when there's no project or no
/// such table, an error when it can't be read.
pub fn factions_table(assets: &Assets) -> Result<Option<Arc<DataTable>>, String> {
    match assets.data_table(FACTIONS_TABLE) {
        Ok(table) => Ok(Some(table)),
        Err(why) => match assets.folder() {
            Some(folder) if folder.join(data_table_path(FACTIONS_TABLE)).exists() => Err(why),
            _ => Ok(None),
        },
    }
}

/// How faction `a` regards faction `b`: a change made while the game runs,
/// else the table's cell, else Neutral (Friendly to itself).
pub fn relation(
    world: &World,
    table: Option<&DataTable>,
    a: &str,
    b: &str,
) -> Result<Relation, String> {
    if a == b {
        return Ok(Relation::Friendly);
    }
    if let Some(changed) = changed(world)?
        .get(a)
        .and_then(|row| row.get(b))
        .and_then(Json::as_str)
    {
        return Relation::from_name(changed).ok_or_else(|| {
            format!("Teams' {CHANGED_RELATIONS} says {changed} for {a} toward {b}, not {NAMES}")
        });
    }
    let Some(table) = table else {
        return Ok(Relation::Neutral);
    };
    let (Some(row), Some(column)) = (table.row(a), table.column(b)) else {
        return Ok(Relation::Neutral);
    };
    let cell = row.cell(column);
    let text = cell.as_text().unwrap_or_default();
    if text.is_empty() {
        return Ok(Relation::Neutral);
    }
    Relation::from_name(text).ok_or_else(|| {
        format!("the factions table's row {a} says {text} in the column {b}, not {NAMES}")
    })
}

/// The relations changed while the game runs, by faction then the other.
fn changed(world: &World) -> Result<Map<String, Json>, String> {
    let text = world
        .service(ClassName::Teams)
        .and_then(|teams| world.get(teams))
        .and_then(|teams| match teams.attribute(CHANGED_RELATIONS) {
            Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
            _ => None,
        });
    let Some(text) = text else {
        return Ok(Map::new());
    };
    match serde_json::from_str(&text) {
        Ok(Json::Object(map)) => Ok(map),
        _ => Err(format!(
            "Teams' {CHANGED_RELATIONS} isn't a JSON object of relations: {text}"
        )),
    }
}

/// Changes how faction `a` regards `b` from now on, in the Teams attribute
/// that replicates it.
pub fn set_relation(world: &mut World, a: &str, b: &str, relation: Relation) -> Result<(), String> {
    if a.is_empty() || b.is_empty() {
        return Err("a faction's name can't be empty".to_owned());
    }
    let mut changed = changed(world)?;
    let row = changed
        .entry(a.to_owned())
        .or_insert_with(|| Json::Object(Map::new()));
    if let Json::Object(row) = row {
        row.insert(b.to_owned(), Json::String(relation.name().to_owned()));
    } else {
        *row = Json::Object(Map::from_iter([(
            b.to_owned(),
            Json::String(relation.name().to_owned()),
        )]));
    }
    let teams = world
        .service(ClassName::Teams)
        .ok_or("this game has no Teams service")?;
    let text = Json::Object(changed).to_string();
    world
        .set_attribute(teams, CHANGED_RELATIONS, Some(Value::String(text)))
        .map_err(|err| err.to_string())
}

/// The FactionService system. Both sides have one.
#[derive(Clone, Copy, Default)]
pub struct FactionService;

/// The service, as scripts see it.
#[derive(Clone, Copy)]
struct LuaFactionService;

/// A faction's name from a script: a string, or an Instance's faction
/// (`None` when it's in none).
fn faction_arg(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<Option<String>> {
    if let mlua::Value::String(name) = &value {
        return Ok(Some(name.to_string_lossy()));
    }
    match LuaInstance::from_lua(value.clone(), lua) {
        Ok(LuaInstance(id)) => {
            let world = lent_world(lua)?;
            world.get(id).ok_or_else(system::destroyed)?;
            Ok(faction_of(&world, id))
        }
        Err(_) => Err(mlua::Error::runtime(format!(
            "FactionService:{method} takes a faction's name or an Instance, not a {}",
            type_name(lua, &value)
        ))),
    }
}

impl UserData for LuaFactionService {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("GetFaction", |lua, _, instance: LuaInstance| {
            let world = lent_world(lua)?;
            world.get(instance.0).ok_or_else(system::destroyed)?;
            Ok(faction_of(&world, instance.0))
        });
        methods.add_method(
            "GetRelation",
            |lua, _, (a, b): (mlua::Value, mlua::Value)| {
                let a = faction_arg(lua, a, "GetRelation")?;
                let b = faction_arg(lua, b, "GetRelation")?;
                let (Some(a), Some(b)) = (a, b) else {
                    return Ok(None);
                };
                let table = factions_table(&system::assets(lua)).map_err(mlua::Error::runtime)?;
                let world = lent_world(lua)?;
                relation(&world, table.as_deref(), &a, &b)
                    .map(|relation| Some(relation.name()))
                    .map_err(|why| {
                        mlua::Error::runtime(format!("FactionService:GetRelation: {why}"))
                    })
            },
        );
        methods.add_method(
            "SetRelation",
            |lua, _, (a, b, to): (mlua::Value, mlua::Value, String)| {
                if system::side(lua) == Side::Client {
                    return Err(mlua::Error::runtime(
                        "FactionService:SetRelation only works in a Script, because relations \
                         are the server's to change. This is a ClientScript, which runs on the \
                         player's device: ask the server with a NetworkEvent's FireServer.",
                    ));
                }
                let bad = |why: String| {
                    mlua::Error::runtime(format!("FactionService:SetRelation: {why}"))
                };
                let a = faction_arg(lua, a, "SetRelation")?
                    .ok_or_else(|| bad("the first Instance is in no faction".to_owned()))?;
                let b = faction_arg(lua, b, "SetRelation")?
                    .ok_or_else(|| bad("the second Instance is in no faction".to_owned()))?;
                let to = Relation::from_name(&to)
                    .ok_or_else(|| bad(format!("a relation is {NAMES}, not {to}")))?;
                let mut world = lent_world_mut(lua)?;
                set_relation(&mut world, &a, &b, to).map_err(bad)
            },
        );
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("FactionService"));
    }
}

impl GameSystem for FactionService {
    fn services(&self) -> &'static [&'static str] {
        &["FactionService"]
    }

    fn service(&self, lua: &Lua, _name: &str) -> mlua::Result<mlua::Value> {
        LuaFactionService.into_lua(lua)
    }
}

#[cfg(test)]
#[path = "faction_tests.rs"]
mod tests;
