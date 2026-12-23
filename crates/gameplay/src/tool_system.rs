//! The Tools system (Phase 45, moved here by roadmap L7): Tools and
//! Inventories (`tool`), their methods and a Humanoid's `EquipTool` and
//! `UnequipTools`, and the events they fire. Hosts call [`step_tools`] in
//! frame step 1 on every device and [`place_tools`] after the Animators
//! pose the characters, and draw the hotbar for [`player_inventory`].
//!
//! The server owns every Inventory. A device that joined a game sends its
//! player's hotbar keys, Drop and Primary to the server as game system
//! requests ([`ToolAsk`]); the server checks each against the player's own
//! Inventory and does it as it does its own player's keys, firing the
//! Tool's `Activated` and `Deactivated` for its Scripts. The joined device
//! fires those two for its LocalScripts at once, and `Equipped` and
//! `Unequipped` when the server's change reaches it.

use std::cell::RefCell;

use axcenity_anim::Poses;
use axcenity_core::{ClassName, InstanceId, World};
use axcenity_script::system::{self, GameSystem};
use axcenity_script::{MAX_CHANGE_ROUNDS, ScriptRuntime, Side, lent_world};
use mlua::{Function, Lua};

use crate::tool::{self, Fired, SharedToolChanges, ToolAsk, Tools};

/// Tools and Inventories: see the module documentation. One per runtime;
/// [`crate::install`] adds it.
#[derive(Default)]
pub struct ToolSystem {
    /// What scripts on both sides changed, until the next sync.
    pub(crate) changes: SharedToolChanges,
    /// What was last fired, and the player's hotbar keys.
    tools: RefCell<Tools>,
    /// What joined players' devices asked, with the Player who asked, for
    /// the next [`step_tools`] to serve.
    requests: RefCell<Vec<(ToolAsk, InstanceId)>>,
}

impl ToolSystem {
    /// Fires `fired` on both sides (or the one each names), for the
    /// Instances still there.
    fn fire(runtime: &mut ScriptRuntime, world: &mut World, fired: &[Fired]) {
        if fired.is_empty() {
            return;
        }
        for side in [Side::Server, Side::Client] {
            runtime.run_on(side, world, |lua| {
                for event in fired
                    .iter()
                    .filter(|event| event.only.is_none_or(|only| only == side))
                {
                    if lent_world(lua).is_ok_and(|world| world.contains(event.instance)) {
                        system::fire_instance_event(lua, event.instance, event.event, ());
                    }
                }
            });
            runtime.fire_change_rounds(world);
        }
    }
}

impl GameSystem for ToolSystem {
    fn added(&self, lua: &Lua) {
        lua.set_app_data(self.changes.clone());
    }

    fn methods(&self, lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
        tool::methods(lua)
    }

    /// Fires `Unequipped` and `Equipped` for the Inventories scripts and
    /// the tools step changed.
    fn fire_events(&self, runtime: &mut ScriptRuntime, world: &mut World) -> bool {
        sync(runtime, world)
    }

    /// A joined player's hotbar key, Drop or Primary, for the next
    /// [`step_tools`] to check and serve.
    fn requested(
        &self,
        name: &str,
        target: InstanceId,
        player: InstanceId,
        _args: &[axcenity_script::RemoteValue],
    ) {
        if let Some(ask) = ToolAsk::from_request(name, target) {
            self.requests.borrow_mut().push((ask, player));
        }
    }
}

/// Fires `Unequipped` and `Equipped` once for the Inventories that
/// changed (`Tools::sync`); false when none did.
fn sync(runtime: &mut ScriptRuntime, world: &mut World) -> bool {
    let fired = {
        let Some(system) = runtime.system::<ToolSystem>() else {
            return false;
        };
        let mut tools = system.tools.borrow_mut();
        tools.note(std::mem::take(&mut *system.changes.0.borrow_mut()));
        if tools.dirty.is_empty() {
            return false;
        }
        tools.sync(world)
    };
    ToolSystem::fire(runtime, world, &fired);
    true
}

/// Frame step 1, after `step_prompts`, on every device: on a server,
/// characters with an Inventory pick up the dropped Tools they touch,
/// while there's room; the player's number keys, mouse wheel and
/// controller bumpers pick a hotbar slot, Drop drops the Tool in hand,
/// and Primary fires its `Activated` and `Deactivated`, in Scripts and
/// then in LocalScripts, after `Equipped` and `Unequipped`. Then the
/// server serves what joined players' devices asked. A joined device asks
/// its server instead (see the module documentation).
pub fn step_tools(runtime: &mut ScriptRuntime, world: &mut World) {
    runtime.fire_changes(world);
    let Some(system) = runtime.system::<ToolSystem>() else {
        return;
    };
    let input = runtime.prompt_input();
    let assets = runtime.assets();
    let following = runtime.is_client_only();
    let local = runtime.local_player();
    let mine = own_inventory(runtime, world);
    let (mut fired, asks) = system
        .tools
        .borrow_mut()
        .step(world, &assets, &input, mine, following);
    if following {
        let requests: Vec<_> = local
            .zip(mine)
            .map(|(player, inventory)| {
                asks.iter()
                    .map(|ask| (ask.request(inventory), player))
                    .collect()
            })
            .unwrap_or_default();
        if !requests.is_empty() {
            runtime.run_on(Side::Client, world, |lua| {
                for ((name, target), player) in requests {
                    system::send_request(lua, name, target, player, Vec::new());
                }
            });
        }
    } else {
        let requests = std::mem::take(&mut *system.requests.borrow_mut());
        let mut tools = system.tools.borrow_mut();
        for (ask, player) in requests {
            fired.extend(tools.serve_request(world, &assets, player, ask));
        }
    }
    // Equipped and Unequipped first, then Activated.
    for _ in 0..MAX_CHANGE_ROUNDS {
        if !sync(runtime, world) {
            break;
        }
    }
    ToolSystem::fire(runtime, world, &fired);
}

/// Frame step 4, after the Animators pose the characters: each Tool in
/// hand moves to its character's right hand, the bone posed as `poses`
/// has it.
pub fn place_tools(runtime: &mut ScriptRuntime, world: &mut World, poses: &Poses) {
    runtime.fire_changes(world);
    tool::place_held(world, &runtime.assets(), poses);
    runtime.fire_changes(world);
}

/// The first Player's character's Inventory (or the first character a
/// controller drives). In multiplayer that's not this device's player's:
/// hosts draw the hotbar for [`own_inventory`].
pub fn player_inventory(world: &World) -> Option<InstanceId> {
    tool::player_inventory(world)
}

/// The Inventory of the player on this device: in its Player's
/// `Character`, which the default hotbar shows (unless its
/// `HotbarEnabled` is off) and the player's keys use. A game whose player
/// has no Character (a character placed in the Workspace) plays the one a
/// controller drives, unless it's another Player's; a dedicated server or
/// a joined device without a character of its own has none.
pub fn own_inventory(runtime: &ScriptRuntime, world: &World) -> Option<InstanceId> {
    let local = runtime.local_player();
    local
        .and_then(|player| world.get(player)?.property("Character")?.as_instance())
        .and_then(|character| axcenity_core::tool::inventory_in(world, character))
        .or_else(|| {
            let inventory = tool::player_inventory(world)?;
            let character = world.get(inventory)?.parent()?;
            let owner = system::player_of(world, character);
            (!runtime.is_client_only()
                && !runtime.is_dedicated()
                && (owner.is_none() || owner == local))
                .then_some(inventory)
        })
}
