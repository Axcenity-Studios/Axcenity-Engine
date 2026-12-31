//! Axcenity's game systems outside the scripting core (roadmap L7). Each
//! one is an [`axcenity_script::GameSystem`]: the services it adds to `game:GetService` and
//! a step that runs once per frame on each side. [`install`] adds them all
//! to a [`ScriptRuntime`]; hosts get one with them through
//! `axcenity_sim::script_runtime`.
//!
//! - `debris`: `Debris:AddItem`, which destroys Instances later.
//! - `character_system`: Health and damage (`health`) and Humanoids
//!   (`humanoid`), with fall damage, regeneration and DamageZones.
//! - `ability_system`: Abilities and Effects (`ability`), their methods,
//!   the server's step and players' activation requests.
//! - `tool_system`: Tools and Inventories (`tool`), their methods and a
//!   Humanoid's `EquipTool`, pickups, the hotbar and the Tool in hand.
//! - `story`: dialogues and quests (`DialogueService` in `dialogue`,
//!   `QuestService` in `quest`), with the hooks that run them from the
//!   player's keys and ProximityPrompts.
//! - `path_service`: `PathService`, paths on the game's navigation mesh
//!   for scripts, and their `Blocked` checks after each rebuild.
//! - `combat`: hand combat's rules (attacks, combos, buffered presses,
//!   hit stop, blocks and parries, reactions by weight), pure.
//! - `combat_system`: the Fighter Instance, the player's attack and block
//!   keys, and the step that plays attacks, finds what they strike and
//!   deals damage and reactions; hosts call `step_combat`.
//! - `mechanism`: Mechanisms (doors, drawers, lids, valves), which the
//!   server opens and closes, their prompts, locks, keys and power.

use axcenity_script::ScriptRuntime;

pub mod ability;
mod ability_system;
mod character_system;
pub mod combat;
mod combat_feel;
mod combat_knockout;
mod combat_net;
mod combat_system;
pub mod condition;
mod debris;
pub mod description;
mod description_system;
pub mod dialogue;
pub mod doors;
pub mod equipment;
pub mod faction;
pub mod firearm;
mod firearm_service;
pub mod gameplay_id;
mod gameplay_service;
pub mod health;
pub mod humanoid;
pub mod item_grid;
mod item_keeping;
pub mod item_requests;
mod item_service;
pub mod items;
pub mod mechanism;
pub mod moving_platform;
mod path_service;
pub mod pickups;
pub mod title_screen;
pub mod game_result;
pub mod quest;
mod starting_items;
pub mod stats;
mod story;
pub mod tool;
mod tool_system;
pub mod world_items;

#[cfg(test)]
mod ability_tests;
#[cfg(test)]
mod moving_platform_tests;
#[cfg(test)]
mod bus_door_tests;
#[cfg(test)]
mod bus_line_door_tests;
#[cfg(test)]
mod combat_tests;
#[cfg(test)]
mod debris_tests;
#[cfg(test)]
mod description_tests;
#[cfg(test)]
mod dialogue_tests;
#[cfg(test)]
mod firearm_tests;
#[cfg(test)]
mod health_tests;
#[cfg(test)]
mod hill_steps_walk_tests;
#[cfg(test)]
mod humanoid_tests;
#[cfg(test)]
mod balcony_walk_tests;
#[cfg(test)]
mod items_bench;
#[cfg(test)]
mod door_approach_tests;
#[cfg(test)]
mod mechanism_tests;
#[cfg(test)]
mod path_tests;
#[cfg(test)]
mod pickup_tests;
#[cfg(test)]
mod railing_walk_tests;
#[cfg(test)]
mod title_screen_tests;
#[cfg(test)]
mod game_result_tests;
#[cfg(test)]
mod stair_walk_tests;
#[cfg(test)]
mod system_tests;
#[cfg(test)]
mod tool_tests;

pub use ability_system::{AbilitySystem, ability_bar, ability_requests, step_abilities};
pub use character_system::{
    CharacterSystem, animate_humanoids_following, fire_landed, share_nav_mesh, step_health,
    step_humanoids,
};
pub use combat_net::FIGHTER_ORDER;
pub use combat_system::{
    ASK_REQUEST as FIGHTER_ASK_REQUEST, CombatSystem, HEAVY_HOLD, step_combat,
};
pub use debris::Debris;
pub use description_system::DescriptionSystem;
pub use doors::DoorSystem;
pub use faction::FactionService;
pub use firearm_service::{FirearmService, shot_layer_weights};
pub use gameplay_service::GameplayService;
pub use item_grid::GridDrop;
pub use item_service::{ItemService, item_dropped};
pub use mechanism::MechanismSystem;
pub use path_service::PathService;
pub use story::{Story, dialogue_active, dialogue_view, quest_tracker};
pub use tool_system::{ToolSystem, own_inventory, place_tools, player_inventory, step_tools};

/// Adds every game system to `runtime`, in their step order. Call it before
/// any script starts.
pub fn install(runtime: &mut ScriptRuntime) {
    runtime.add_system(Debris);
    // Abilities before Health: both fire first, and the Health events
    // Effects cause fire after the Abilities' in the same round.
    runtime.add_system(AbilitySystem::default());
    runtime.add_system(CharacterSystem::default());
    runtime.add_system(DescriptionSystem::default());
    runtime.add_system(ToolSystem::default());
    runtime.add_system(Story::default());
    runtime.add_system(PathService::default());
    runtime.add_system(GameplayService);
    runtime.add_system(FactionService);
    runtime.add_system(ItemService::default());
    runtime.add_system(FirearmService::default());
    runtime.add_system(DoorSystem::default());
    runtime.add_system(pickups::PickupSystem::default());
    runtime.add_system(title_screen::TitleScreenSystem::default());
    runtime.add_system(game_result::GameResultSystem::default());
    runtime.add_system(MechanismSystem::default());
    runtime.add_system(moving_platform::MovingPlatformSystem::default());
    runtime.add_system(CombatSystem::default());
}

/// A [`ScriptRuntime`] with every game system, for hosts and tests.
pub fn script_runtime() -> ScriptRuntime {
    let mut runtime = ScriptRuntime::new();
    install(&mut runtime);
    runtime
}

#[cfg(test)]
mod format_pins;
