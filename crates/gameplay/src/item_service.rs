//! `game:GetService("ItemService")` (feature expansion AE-01.2): scripts'
//! side of the item rules in [`crate::items`]. Scripts change items; both
//! sides read them (a ClientScript reads what its device has). Every
//! change is a transaction that returns `true`, or `false` and why it was
//! refused; a wrong argument is an error. `Changed(container)` fires on
//! both sides after each change, with the other change events: it follows
//! the store's revisions, so it fires on a player's device too when the
//! server's changes arrive there.
//!
//! A ClientScript asks for moves with `RequestMove`, `RequestSplit` and
//! `RequestSwap` ([`crate::item_requests`]); the server serves them here,
//! and `RequestRefused(player, why)` fires on the server for each it turns
//! down. Equipment (`Equip`, `Unequip`, `GetEquipped`) is
//! [`crate::equipment`]; the server keeps holders' stat modifiers and
//! Tools in hand following it each round.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use axcenity_core::items::{ItemId, ItemRecord};
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_script::system::{self, LuaVector3, type_name};
use axcenity_script::{GameSystem, LuaInstance, ScriptRuntime, Side, lent_world, lent_world_mut};
use mlua::{FromLua, IntoLua, Lua, MetaMethod, MultiValue, Table, UserData, UserDataMethods};

use crate::ability_system::AbilitySystem;
use crate::equipment::{self, Worn};
use crate::item_grid::{self, GridDrop, GridView};
use crate::item_keeping::{self, Keeping};
use crate::item_requests::{self, ItemRequest};
use crate::items::{self, Ledger, Target};
use crate::starting_items::Starting;
use crate::tool_system::ToolSystem;
use crate::world_items;

const SERVICE: &str = "ItemService";

/// What the system keeps between calls: the ledger, the store's version
/// `Changed` last fired for, and players' requests not served yet.
#[derive(Default)]
struct ItemState {
    ledger: Ledger,
    seen: u64,
    requests: Vec<(InstanceId, ItemRequest)>,
    keeping: Keeping,
    starting: Starting,
    /// What went wrong giving StartingItems, for Output.
    problems: Vec<String>,
    worn: Worn,
    /// What this device's ItemGrids show.
    grids: GridView,
}

impl ItemState {
    /// What players kept comes back, then empty containers get their
    /// StartingItems.
    fn fill_pending(
        &mut self,
        world: &mut World,
        saves: &mut axcenity_save::Saves,
        defs: &impl items::Definitions,
    ) {
        self.keeping.restore_pending(world, saves, &mut self.ledger);
        let problems = self.starting.seed_pending(world, defs, &mut self.ledger);
        self.problems.extend(problems);
    }
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<ItemState>>);

/// The ItemService system. Both sides have one.
#[derive(Clone, Default)]
pub struct ItemService {
    state: Shared,
}

impl ItemService {
    /// What was given and taken through ItemService so far.
    pub fn ledger(&self) -> Ledger {
        self.state.0.borrow().ledger.clone()
    }
}

/// The service, as scripts see it.
#[derive(Clone, Copy)]
struct LuaItemService;

fn bad(method: &str, why: impl std::fmt::Display) -> mlua::Error {
    mlua::Error::runtime(format!("ItemService:{method}: {why}"))
}

fn container_arg(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<InstanceId> {
    match LuaInstance::from_lua(value.clone(), lua) {
        Ok(LuaInstance(id)) => Ok(id),
        Err(_) => Err(bad(
            method,
            format!(
                "a container is an ItemContainer, not a {}",
                type_name(lua, &value)
            ),
        )),
    }
}

fn player_arg(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<InstanceId> {
    let id = match LuaInstance::from_lua(value.clone(), lua) {
        Ok(LuaInstance(id)) => Some(id),
        Err(_) => None,
    };
    let is_player = id.is_some_and(|id| {
        lent_world(lua).is_ok_and(|world| {
            world
                .get(id)
                .is_some_and(|p| p.class() == ClassName::Player)
        })
    });
    match id {
        Some(id) if is_player => Ok(id),
        _ => Err(bad(
            method,
            format!("a player is a Player, not {}", shown(lua, &value)),
        )),
    }
}

fn id_arg(lua: &Lua, value: &mlua::Value, method: &str) -> mlua::Result<ItemId> {
    match value {
        mlua::Value::Integer(n) if *n > 0 => Ok(ItemId(*n as u64)),
        mlua::Value::Number(n) if *n >= 1.0 && n.fract() == 0.0 => Ok(ItemId(*n as u64)),
        other => Err(bad(
            method,
            format!(
                "an item's ID is a whole number from GetItems, not {}",
                shown(lua, other)
            ),
        )),
    }
}

fn count_arg(lua: &Lua, value: Option<mlua::Value>, method: &str) -> mlua::Result<Option<u32>> {
    match value {
        None | Some(mlua::Value::Nil) => Ok(None),
        Some(mlua::Value::Integer(n)) if n >= 1 && n <= i64::from(u32::MAX) => Ok(Some(n as u32)),
        Some(mlua::Value::Number(n))
            if n >= 1.0 && n.fract() == 0.0 && n <= f64::from(u32::MAX) =>
        {
            Ok(Some(n as u32))
        }
        Some(other) => Err(bad(
            method,
            format!(
                "a count is a whole number of at least 1, not {}",
                shown(lua, &other)
            ),
        )),
    }
}

fn shown(lua: &Lua, value: &mlua::Value) -> String {
    match value {
        mlua::Value::Integer(n) => n.to_string(),
        mlua::Value::Number(n) => n.to_string(),
        mlua::Value::String(s) => format!("\"{}\"", s.to_string_lossy()),
        other => format!("a {}", type_name(lua, other)),
    }
}

/// An item attribute's value: a boolean, number or string (nil removes).
fn attribute_arg(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<Option<Value>> {
    match value {
        mlua::Value::Nil => Ok(None),
        mlua::Value::Boolean(b) => Ok(Some(Value::Bool(b))),
        mlua::Value::Integer(n) => Ok(Some(Value::Number(n as f64))),
        mlua::Value::Number(n) if n.is_finite() => Ok(Some(Value::Number(n))),
        mlua::Value::String(s) => Ok(Some(Value::String(s.to_string_lossy()))),
        other => Err(bad(
            method,
            format!(
                "an item's attribute is a boolean, a finite number or a string, not {}",
                shown(lua, &other)
            ),
        )),
    }
}

fn attributes_arg(lua: &Lua, value: Option<mlua::Value>) -> mlua::Result<BTreeMap<String, Value>> {
    let mut attributes = BTreeMap::new();
    let Some(mlua::Value::Table(table)) = value else {
        return match value {
            None | Some(mlua::Value::Nil) => Ok(attributes),
            Some(other) => Err(bad(
                "Give",
                format!("the attributes are a table, not {}", shown(lua, &other)),
            )),
        };
    };
    for pair in table.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair?;
        let mlua::Value::String(key) = key else {
            return Err(bad("Give", "an attribute's name is a string"));
        };
        if let Some(value) = attribute_arg(lua, value, "Give")? {
            attributes.insert(key.to_string_lossy(), value);
        }
    }
    Ok(attributes)
}

fn value_to_lua(lua: &Lua, value: &Value) -> mlua::Result<mlua::Value> {
    match value {
        Value::Bool(b) => Ok(mlua::Value::Boolean(*b)),
        Value::Number(n) => Ok(mlua::Value::Number(*n)),
        Value::String(s) => s.as_str().into_lua(lua),
        _ => Ok(mlua::Value::Nil),
    }
}

/// A record as scripts read it: `{Id, Item, Count, Durability, Attributes}`.
fn record_table(lua: &Lua, record: &ItemRecord) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.set("Id", record.id.0)?;
    table.set("Item", record.item.as_str())?;
    table.set("Count", record.count)?;
    table.set("Durability", record.durability)?;
    let attributes = lua.create_table()?;
    for (name, value) in &record.attributes {
        attributes.set(name.as_str(), value_to_lua(lua, value)?)?;
    }
    table.set("Attributes", attributes)?;
    Ok(table)
}

/// Refuses a change from a ClientScript.
fn server_only(lua: &Lua, method: &str) -> mlua::Result<()> {
    if system::side(lua) == Side::Client {
        return Err(mlua::Error::runtime(format!(
            "ItemService:{method} only works in a Script, because items are the server's to \
             change. This is a ClientScript, which runs on the player's device: ask the server \
             with a NetworkEvent's FireServer."
        )));
    }
    Ok(())
}

/// `true`, or `false` and why.
fn outcome(lua: &Lua, result: Result<(), String>) -> mlua::Result<MultiValue> {
    let mut out = MultiValue::new();
    match result {
        Ok(()) => out.push_back(mlua::Value::Boolean(true)),
        Err(why) => {
            out.push_back(mlua::Value::Boolean(false));
            out.push_back(why.into_lua(lua)?);
        }
    }
    Ok(out)
}

/// Refuses a request from a Script, which changes items itself.
fn client_only(lua: &Lua, method: &str, instead: &str) -> mlua::Result<()> {
    if system::side(lua) == Side::Server {
        return Err(bad(
            method,
            format!(
                "is how a ClientScript asks the server; a Script changes items itself with \
                 ItemService:{instead}"
            ),
        ));
    }
    Ok(())
}

/// Sends `request` to the server for the local player: false when there's
/// no player to ask for.
fn ask(lua: &Lua, request: ItemRequest) -> bool {
    let Some(player) = system::local_player(lua) else {
        return false;
    };
    let (target, args) = request.to_message();
    system::send_request(lua, request.name(), target, player, args);
    true
}

/// Runs a change with the World and the ledger. The store notes what
/// changed, for `Changed`.
fn changing(
    lua: &Lua,
    method: &str,
    change: impl FnOnce(&mut World, &mut Ledger) -> Result<(), String>,
) -> mlua::Result<Result<(), String>> {
    server_only(lua, method)?;
    let shared = lua
        .app_data_ref::<Shared>()
        .map(|shared| shared.clone())
        .ok_or_else(|| bad(method, "ItemService isn't set up"))?;
    let mut world = lent_world_mut(lua)?;
    let mut state = shared.0.borrow_mut();
    // What was kept for a player comes back, and StartingItems are given,
    // before the first change.
    if let Ok(saves) = system::saves(lua) {
        let assets = system::assets(lua);
        state.fill_pending(&mut world, &mut saves.borrow_mut(), &assets);
        for problem in std::mem::take(&mut state.problems) {
            system::warn(lua, problem);
        }
    }
    Ok(change(&mut world, &mut state.ledger))
}

impl UserData for LuaItemService {
    fn add_fields<F: mlua::UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("Changed", |_, _| Ok(system::signal(SERVICE, "Changed")));
        fields.add_field_method_get("RequestRefused", |_, _| {
            Ok(system::signal(SERVICE, "RequestRefused"))
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method(
            "Give",
            |lua,
             _,
             (container, item, count, attributes): (
                mlua::Value,
                String,
                Option<mlua::Value>,
                Option<mlua::Value>,
            )| {
                let container = container_arg(lua, container, "Give")?;
                let count = count_arg(lua, count, "Give")?.unwrap_or(1);
                let attributes = attributes_arg(lua, attributes)?;
                let assets = system::assets(lua);
                let result = changing(lua, "Give", |world, ledger| {
                    items::give(world, &assets, ledger, container, &item, count, attributes)
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "Take",
            |lua, _, (container, target, count): (mlua::Value, mlua::Value, Option<mlua::Value>)| {
                let container = container_arg(lua, container, "Take")?;
                let target = match &target {
                    mlua::Value::String(item) => Target::Item(item.to_string_lossy()),
                    other => Target::Record(id_arg(lua, other, "Take")?),
                };
                let count = count_arg(lua, count, "Take")?;
                let result = changing(lua, "Take", |world, ledger| {
                    items::take(world, ledger, container, &target, count)
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "Move",
            |lua,
             _,
             (from, to, id, count): (
                mlua::Value,
                mlua::Value,
                mlua::Value,
                Option<mlua::Value>,
            )| {
                let from = container_arg(lua, from, "Move")?;
                let to = container_arg(lua, to, "Move")?;
                let id = id_arg(lua, &id, "Move")?;
                let count = count_arg(lua, count, "Move")?;
                let assets = system::assets(lua);
                let result = changing(lua, "Move", |world, _| {
                    items::move_item(world, &assets, from, to, id, count)
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "MoveAll",
            |lua, _, (from, to): (mlua::Value, mlua::Value)| {
                let from = container_arg(lua, from, "MoveAll")?;
                let to = container_arg(lua, to, "MoveAll")?;
                let assets = system::assets(lua);
                let result = changing(lua, "MoveAll", |world, _| {
                    items::move_all(world, &assets, from, to)
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "Split",
            |lua, _, (container, id, count): (mlua::Value, mlua::Value, mlua::Value)| {
                let container = container_arg(lua, container, "Split")?;
                let id = id_arg(lua, &id, "Split")?;
                let count = count_arg(lua, Some(count), "Split")?.unwrap_or(0);
                let mut made = None;
                let result = changing(lua, "Split", |world, _| {
                    made = Some(items::split(world, container, id, count)?);
                    Ok(())
                })?;
                let mut out = MultiValue::new();
                match (result, made) {
                    (Ok(()), Some(new)) => out.push_back(new.0.into_lua(lua)?),
                    (Err(why), _) => {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(why.into_lua(lua)?);
                    }
                    (Ok(()), None) => out.push_back(mlua::Value::Nil),
                }
                Ok(out)
            },
        );
        methods.add_method(
            "Swap",
            |lua, _, (container, a, b): (mlua::Value, usize, usize)| {
                let container = container_arg(lua, container, "Swap")?;
                let result = changing(lua, "Swap", |world, _| items::swap(world, container, a, b))?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "SetDurability",
            |lua, _, (container, id, value): (mlua::Value, mlua::Value, Option<f64>)| {
                let container = container_arg(lua, container, "SetDurability")?;
                let id = id_arg(lua, &id, "SetDurability")?;
                if value.is_some_and(|v| !v.is_finite()) {
                    return Err(bad(
                        "SetDurability",
                        "a durability is a finite number or nil",
                    ));
                }
                let result = changing(lua, "SetDurability", |world, _| {
                    items::change(world, container, id, |record| record.durability = value)
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "SetItemAttribute",
            |lua, _, (container, id, name, value): (mlua::Value, mlua::Value, String, mlua::Value)| {
                let container = container_arg(lua, container, "SetItemAttribute")?;
                let id = id_arg(lua, &id, "SetItemAttribute")?;
                let value = attribute_arg(lua, value, "SetItemAttribute")?;
                let result = changing(lua, "SetItemAttribute", |world, _| {
                    items::change(world, container, id, |record| match value {
                        Some(value) => {
                            record.attributes.insert(name, value);
                        }
                        None => {
                            record.attributes.remove(&name);
                        }
                    })
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method("GetItems", |lua, _, container: mlua::Value| {
            let container = container_arg(lua, container, "GetItems")?;
            let world = lent_world(lua)?;
            world.get(container).ok_or_else(system::destroyed)?;
            let list = lua.create_table()?;
            for record in world.items().records(container) {
                list.push(record_table(lua, record)?)?;
            }
            Ok(list)
        });
        methods.add_method("GetItem", |lua, _, id: mlua::Value| {
            let id = id_arg(lua, &id, "GetItem")?;
            let world = lent_world(lua)?;
            let Some((container, record)) = world.items().find(id) else {
                return Ok(mlua::Value::Nil);
            };
            let table = record_table(lua, record)?;
            table.set("Container", LuaInstance(container))?;
            Ok(mlua::Value::Table(table))
        });
        methods.add_method(
            "Count",
            |lua, _, (container, item): (mlua::Value, String)| {
                let container = container_arg(lua, container, "Count")?;
                let world = lent_world(lua)?;
                Ok(items::count(&world, container, &item))
            },
        );
        methods.add_method("Weight", |lua, _, container: mlua::Value| {
            let container = container_arg(lua, container, "Weight")?;
            let assets = system::assets(lua);
            let world = lent_world(lua)?;
            items::weight(&assets, world.items().records(container))
                .map_err(|why| bad("Weight", why))
        });
        methods.add_method(
            "RequestMove",
            |lua,
             _,
             (from, to, id, count): (
                mlua::Value,
                mlua::Value,
                mlua::Value,
                Option<mlua::Value>,
            )| {
                client_only(lua, "RequestMove", "Move")?;
                let request = ItemRequest::Move {
                    from: container_arg(lua, from, "RequestMove")?,
                    to: container_arg(lua, to, "RequestMove")?,
                    id: id_arg(lua, &id, "RequestMove")?,
                    count: count_arg(lua, count, "RequestMove")?,
                };
                Ok(ask(lua, request))
            },
        );
        methods.add_method(
            "RequestSplit",
            |lua, _, (container, id, count): (mlua::Value, mlua::Value, mlua::Value)| {
                client_only(lua, "RequestSplit", "Split")?;
                let request = ItemRequest::Split {
                    container: container_arg(lua, container, "RequestSplit")?,
                    id: id_arg(lua, &id, "RequestSplit")?,
                    count: count_arg(lua, Some(count), "RequestSplit")?.unwrap_or(0),
                };
                Ok(ask(lua, request))
            },
        );
        methods.add_method(
            "RequestSwap",
            |lua, _, (container, a, b): (mlua::Value, usize, usize)| {
                client_only(lua, "RequestSwap", "Swap")?;
                let request = ItemRequest::Swap {
                    container: container_arg(lua, container, "RequestSwap")?,
                    a,
                    b,
                };
                Ok(ask(lua, request))
            },
        );
        methods.add_method(
            "Drop",
            |lua,
             _,
             (container, id, count, position): (
                mlua::Value,
                mlua::Value,
                Option<mlua::Value>,
                Option<mlua::Value>,
            )| {
                let container = container_arg(lua, container, "Drop")?;
                let id = id_arg(lua, &id, "Drop")?;
                let count = count_arg(lua, count, "Drop")?;
                let position = match position {
                    None | Some(mlua::Value::Nil) => None,
                    Some(value) => Some(
                        LuaVector3::from_lua(value.clone(), lua)
                            .map_err(|_| {
                                bad(
                                    "Drop",
                                    format!("a position is a Vector3, not {}", shown(lua, &value)),
                                )
                            })?
                            .0,
                    ),
                };
                let assets = system::assets(lua);
                let mut model = None;
                let result = changing(lua, "Drop", |world, _| {
                    let at = match position {
                        Some(at) => at,
                        None => world
                            .get(container)
                            .and_then(|c| c.parent())
                            .and_then(|player| world_items::drop_position(world, player))
                            .ok_or_else(|| {
                                "with no position, Drop needs a container in a Player with a \
                                 character"
                                    .to_owned()
                            })?,
                    };
                    model = Some(world_items::drop(world, &assets, container, id, count, at)?);
                    Ok(())
                })?;
                let mut out = MultiValue::new();
                match (result, model) {
                    (Ok(()), Some(model)) => out.push_back(LuaInstance(model).into_lua(lua)?),
                    (Err(why), _) => {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(why.into_lua(lua)?);
                    }
                    (Ok(()), None) => out.push_back(mlua::Value::Nil),
                }
                Ok(out)
            },
        );
        methods.add_method(
            "Pickup",
            |lua, _, (world_item, container): (mlua::Value, mlua::Value)| {
                let world_item = match LuaInstance::from_lua(world_item.clone(), lua) {
                    Ok(LuaInstance(id)) => id,
                    Err(_) => {
                        return Err(bad(
                            "Pickup",
                            format!("a world item is its Model, not {}", shown(lua, &world_item)),
                        ));
                    }
                };
                let container = container_arg(lua, container, "Pickup")?;
                let assets = system::assets(lua);
                let result = changing(lua, "Pickup", |world, _| {
                    world_items::pickup(world, &assets, world_item, container)
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "OpenFor",
            |lua, _, (player, container): (mlua::Value, mlua::Value)| {
                let player = player_arg(lua, player, "OpenFor")?;
                let container = container_arg(lua, container, "OpenFor")?;
                server_only(lua, "OpenFor")?;
                let mut world = lent_world_mut(lua)?;
                let instance = world.get(container).ok_or_else(system::destroyed)?;
                let name = instance.name().to_owned();
                if instance.class() != ClassName::ItemContainer {
                    return Err(bad("OpenFor", format!("{name} isn't an ItemContainer")));
                }
                if world.is_server_only(container) {
                    return Err(bad(
                        "OpenFor",
                        format!(
                            "{name} is in ServerStorage or ServerScriptService, which no \
                             player's device gets; move it somewhere they can reach"
                        ),
                    ));
                }
                world.items_mut().open_for(container, player);
                Ok(())
            },
        );
        methods.add_method(
            "CloseFor",
            |lua, _, (player, container): (mlua::Value, mlua::Value)| {
                let player = player_arg(lua, player, "CloseFor")?;
                let container = container_arg(lua, container, "CloseFor")?;
                server_only(lua, "CloseFor")?;
                Ok(lent_world_mut(lua)?
                    .items_mut()
                    .close_for(container, player))
            },
        );
        methods.add_method(
            "Equip",
            |lua, _, (from, equipment, id): (mlua::Value, mlua::Value, mlua::Value)| {
                let from = container_arg(lua, from, "Equip")?;
                let equipment = container_arg(lua, equipment, "Equip")?;
                let id = id_arg(lua, &id, "Equip")?;
                let assets = system::assets(lua);
                let result = changing(lua, "Equip", |world, _| {
                    equipment::equip(world, &assets, from, equipment, id)
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "Unequip",
            |lua, _, (equipment, slot, to): (mlua::Value, String, mlua::Value)| {
                let equipment = container_arg(lua, equipment, "Unequip")?;
                let to = container_arg(lua, to, "Unequip")?;
                let assets = system::assets(lua);
                let result = changing(lua, "Unequip", |world, _| {
                    equipment::unequip(world, &assets, equipment, &slot, to)
                })?;
                outcome(lua, result)
            },
        );
        methods.add_method(
            "GetEquipped",
            |lua, _, (equipment, slot): (mlua::Value, String)| {
                let equipment = container_arg(lua, equipment, "GetEquipped")?;
                let assets = system::assets(lua);
                let world = lent_world(lua)?;
                world.get(equipment).ok_or_else(system::destroyed)?;
                let Some(id) = equipment::equipped_in(&world, &assets, equipment, &slot) else {
                    return Ok(mlua::Value::Nil);
                };
                let record = world.items().records(equipment).iter().find(|r| r.id == id);
                match record {
                    Some(record) => Ok(mlua::Value::Table(record_table(lua, record)?)),
                    None => Ok(mlua::Value::Nil),
                }
            },
        );
        methods.add_method(
            "RequestEquip",
            |lua, _, (from, equipment, id): (mlua::Value, mlua::Value, mlua::Value)| {
                client_only(lua, "RequestEquip", "Equip")?;
                let request = ItemRequest::Equip {
                    from: container_arg(lua, from, "RequestEquip")?,
                    equipment: container_arg(lua, equipment, "RequestEquip")?,
                    id: id_arg(lua, &id, "RequestEquip")?,
                };
                Ok(ask(lua, request))
            },
        );
        methods.add_method(
            "RequestUnequip",
            |lua, _, (equipment, slot, to): (mlua::Value, String, mlua::Value)| {
                client_only(lua, "RequestUnequip", "Unequip")?;
                let request = ItemRequest::Unequip {
                    equipment: container_arg(lua, equipment, "RequestUnequip")?,
                    slot,
                    to: container_arg(lua, to, "RequestUnequip")?,
                };
                Ok(ask(lua, request))
            },
        );
        methods.add_method(
            "RequestDrop",
            |lua, _, (container, id, count): (mlua::Value, mlua::Value, Option<mlua::Value>)| {
                client_only(lua, "RequestDrop", "Drop")?;
                let request = ItemRequest::Drop {
                    container: container_arg(lua, container, "RequestDrop")?,
                    id: id_arg(lua, &id, "RequestDrop")?,
                    count: count_arg(lua, count, "RequestDrop")?,
                };
                Ok(ask(lua, request))
            },
        );
        methods.add_method("RequestPickup", |lua, _, world_item: mlua::Value| {
            client_only(lua, "RequestPickup", "Pickup")?;
            let Ok(LuaInstance(world_item)) = LuaInstance::from_lua(world_item.clone(), lua) else {
                return Err(bad(
                    "RequestPickup",
                    format!("a world item is its Model, not {}", shown(lua, &world_item)),
                ));
            };
            Ok(ask(lua, ItemRequest::Pickup { world_item }))
        });
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok(SERVICE));
    }
}

impl ItemService {
    /// Holders' stat modifiers and Tools in hand follow what's equipped.
    fn sync_worn(&self, runtime: &ScriptRuntime, world: &mut World) {
        let (Some(abilities), Some(tools)) = (
            runtime.system::<AbilitySystem>(),
            runtime.system::<ToolSystem>(),
        ) else {
            return;
        };
        let assets = runtime.assets();
        let abilities = abilities.abilities.clone();
        let changes = tools.changes.clone();
        self.state.0.borrow_mut().worn.sync(
            world,
            &assets,
            &mut abilities.0.borrow_mut().stats,
            &mut changes.0.borrow_mut(),
        );
    }
}

/// For hosts: an item was dragged onto an ItemGrid (`ui::UiEvent::ItemDropped`).
/// `ItemDropped(itemId, fromGrid, cell)` fires on the grid in ClientScripts;
/// then, with its `MovesItems` on, the local player asks for the move
/// ([`item_grid::drop_request`]): from this device's server at once, or as
/// a request to the server this device follows, checked like any other.
pub fn item_dropped(runtime: &mut ScriptRuntime, world: &mut World, drop: GridDrop) {
    if !world.contains(drop.to) {
        return;
    }
    runtime.fire_changes(world);
    let cell = drop.cell.map(|cell| cell as f64 + 1.0);
    runtime.run_on(Side::Client, world, |lua| {
        system::fire_instance_event(
            lua,
            drop.to,
            "ItemDropped",
            (drop.item.0 as f64, LuaInstance(drop.from), cell),
        );
    });
    runtime.fire_change_rounds(world);
    let moves = world
        .get(drop.to)
        .and_then(|grid| grid.property("MovesItems"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let (Some(request), Some(player), true) = (
        item_grid::drop_request(world, &drop),
        runtime.local_player(),
        moves,
    ) else {
        return;
    };
    if runtime.is_client_only() {
        runtime.run_on(Side::Client, world, |lua| {
            let (target, args) = request.to_message();
            system::send_request(lua, request.name(), target, player, args);
        });
    } else if let Some(service) = runtime.system::<ItemService>() {
        service
            .state
            .0
            .borrow_mut()
            .requests
            .push((player, request));
        runtime.fire_changes(world);
    }
}

impl GameSystem for ItemService {
    fn services(&self) -> &'static [&'static str] {
        &[SERVICE]
    }

    fn service(&self, lua: &Lua, _name: &str) -> mlua::Result<mlua::Value> {
        LuaItemService.into_lua(lua)
    }

    fn type_name(&self, data: &mlua::AnyUserData) -> Option<&'static str> {
        data.is::<LuaItemService>().then_some(SERVICE)
    }

    fn added(&self, lua: &Lua) {
        lua.set_app_data(self.state.clone());
    }

    /// ItemContainers in PlayerSetup are copied into the joining Player,
    /// with what was kept for them, before `PlayerAdded` fires.
    fn player_joining(&self, runtime: &ScriptRuntime, world: &mut World, player: InstanceId) {
        if runtime.is_client_only() {
            return;
        }
        item_keeping::copy_setup(world, player);
        let assets = runtime.assets();
        self.state
            .0
            .borrow_mut()
            .fill_pending(world, &mut runtime.saves_mut(), &assets);
    }

    /// A world item's Pickup prompt picks it up for the local player: on
    /// this device's server at once, or as a request to the server this
    /// device follows.
    fn prompt_triggered(
        &self,
        runtime: &mut ScriptRuntime,
        world: &mut World,
        prompt: InstanceId,
        _input: &axcenity_script::PromptInput,
    ) {
        let is_pickup = world
            .get(prompt)
            .is_some_and(|p| p.class() == ClassName::ProximityPrompt && p.name() == "Pickup");
        let Some(container) = is_pickup
            .then(|| world_items::world_item_container(world, prompt))
            .flatten()
        else {
            return;
        };
        let Some(player) = runtime.local_player() else {
            return;
        };
        let world_item = world
            .get(container)
            .and_then(|c| c.parent())
            .unwrap_or(container);
        let request = ItemRequest::Pickup { world_item };
        if runtime.is_client_only() {
            runtime.run_on(Side::Client, world, |lua| {
                let (target, args) = request.to_message();
                system::send_request(lua, request.name(), target, player, args);
            });
        } else {
            self.state.0.borrow_mut().requests.push((player, request));
            runtime.fire_changes(world);
        }
    }

    fn requested(
        &self,
        name: &str,
        target: InstanceId,
        player: InstanceId,
        args: &[axcenity_script::RemoteValue],
    ) {
        if let Some(request) = ItemRequest::from_message(name, target, args) {
            self.state.0.borrow_mut().requests.push((player, request));
        }
    }

    /// Serves players' requests, firing `RequestRefused` on the server
    /// for each turned down; then fires `Changed(container)` on both sides
    /// for each container whose records changed since it last looked and
    /// that's still there.
    fn fire_events(&self, runtime: &mut ScriptRuntime, world: &mut World) -> bool {
        let requests = std::mem::take(&mut self.state.0.borrow_mut().requests);
        let mut refused = Vec::new();
        if !requests.is_empty() {
            let assets = runtime.assets();
            for (player, request) in requests {
                if let Err(why) = item_requests::serve(world, &assets, player, &request) {
                    refused.push((player, why));
                }
            }
        }
        if !refused.is_empty() {
            runtime.run_on(Side::Server, world, |lua| {
                for (player, why) in refused {
                    system::fire(lua, SERVICE, "RequestRefused", (LuaInstance(player), why));
                }
            });
            runtime.fire_change_rounds(world);
        }
        let server = !runtime.is_client_only();
        if server {
            let assets = runtime.assets();
            let problems = {
                let mut state = self.state.0.borrow_mut();
                state.fill_pending(world, &mut runtime.saves_mut(), &assets);
                std::mem::take(&mut state.problems)
            };
            if !problems.is_empty() {
                runtime.run_on(Side::Server, world, |lua| {
                    for problem in problems {
                        system::warn(lua, problem);
                    }
                });
            }
            self.sync_worn(runtime, world);
        }
        {
            let assets = runtime.assets();
            let generation = assets.generation();
            let local = runtime.local_player();
            self.state
                .0
                .borrow_mut()
                .grids
                .refresh(world, &assets, local, generation);
        }
        let store = world.items();
        let changed: Vec<InstanceId> = {
            let mut state = self.state.0.borrow_mut();
            // A world swapped for another (a level, a load) starts over.
            if store.version() < state.seen {
                state.seen = 0;
            }
            let changed = store.changed_since(state.seen);
            state.seen = store.version();
            changed
        };
        let changed: Vec<InstanceId> = changed
            .into_iter()
            .filter(|&id| world.contains(id))
            .collect();
        if server {
            item_keeping::keep_changed(world, &mut runtime.saves_mut(), &changed);
        }
        if changed.is_empty() {
            return false;
        }
        for side in [Side::Server, Side::Client] {
            runtime.run_on(side, world, |lua| {
                for &container in &changed {
                    system::fire(lua, SERVICE, "Changed", LuaInstance(container));
                }
            });
            runtime.fire_change_rounds(world);
        }
        true
    }
}

#[cfg(test)]
#[path = "item_service_tests.rs"]
mod tests;
