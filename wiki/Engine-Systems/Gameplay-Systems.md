---
title: Gameplay systems
type: system
status: current
implementation: implemented
crates: [gameplay, script, sim]
source: [crates/script/src/system.rs, crates/gameplay/src/lib.rs, crates/gameplay/src/ability_system.rs, crates/gameplay/src/tool_system.rs, crates/gameplay/src/character_system.rs, crates/gameplay/src/story.rs, crates/gameplay/src/debris.rs, crates/gameplay/src/description_system.rs, crates/gameplay/src/description.rs, crates/gameplay/src/gameplay_service.rs, crates/gameplay/src/faction.rs]
docs: [docs/architecture/game-systems.md, crates/gameplay/CLAUDE.md]
verified: 2026-11-14
verified_commit: f903964e
tags: [system/gameplay, scripting]
---

# Gameplay systems

> [!summary]
> Roadmap **L7** (PRs #68, #72, #77, #82, #85, 2026-11-11) moved gameplay systems out of `script` into the **`gameplay`** crate, so `ScriptRuntime` shrinks toward the Luau core (interpreter, sandbox, scheduler, Instances, events). Each system implements **`script::GameSystem`** (`crates/script/src/system.rs`): the services it adds, Instance methods, read-only and kept properties, a per-frame step, input and prompt hooks, event firing and network activation requests. **Implemented**: Debris, Abilities and Effects, Tools and Inventories, Health and Humanoids, and Story (dialogues and quests). **Players stays in `script`** by Paul's decision (it's part of the multiplayer core), which ends L7 ([ADR-0019](../Architecture/Architecture-Decisions/ADR-0019-Gameplay-Systems-Through-GameSystem.md)). Character Studio overhaul CO3 added a sixth system that was never in `script`: **character descriptions** (`DescriptionSystem`).

## Architecture

```mermaid
flowchart LR
  subgraph script["script (Luau core)"]
    RT[ScriptRuntime] --> GS["GameSystem trait<br/>services, methods, fields,<br/>step, step_input, fire_events"]
    SYS["axcenity_script::system<br/>public helpers for systems"]
  end
  subgraph gameplay
    D[Debris]
    A[Abilities and Effects]
    T[Tools and Inventories]
    H[Health and Humanoids]
    S["Story: DialogueService,<br/>QuestService"]
    C["Character descriptions<br/>(DescriptionSystem)"]
    G["GameplayService (conditions),<br/>FactionService"]
    M["Mechanisms<br/>(doors, drawers, valves)"]
  end
  D & A & T & H & S & C & G & M -- implement --> GS
  D & A & T & H & S & C & G & M -- use only --> SYS
  INST["gameplay::install(runtime)"] --> RT
  SIMRT["sim::script_runtime()<br/>= ScriptRuntime::new() + install"] --> INST
  HOSTS[player, editor Play, server, test runner] --> SIMRT
```

- **Every host** builds its runtime with `axcenity_sim::script_runtime()`. A bare `ScriptRuntime::new()` (script's own tests, the edit-time Console, plugins' `EditRuntime`) has no gameplay systems.
- Hosts call the systems' frame functions from the shared schedule: `gameplay::step_humanoids`, `fire_landed`, `step_tools`, `step_abilities` (frame step 1), `step_health` (step 4, server), `place_tools` (after Animators); UI reads `ability_bar`, `player_inventory`, `dialogue_view`, `quest_tracker`.
- Event order is preserved: Abilities then Health fire **first** (before the engine's Players and levels events), Tools fire after.
- **`DescriptionSystem`** (`crates/gameplay/src/description_system.rs`, CO3) adds a `HumanoidDescription`'s methods, `Humanoid:ApplyDescription` and `GetAppliedDescription`, and `Players:CreateHumanoidModelFromDescription`. Its `step` runs the applier's `DescriptionSync`, so a description kept in a character is applied where the world is loaded or replicated and again when a script changes it; no host calls it. The applier itself (`crates/gameplay/src/description.rs`) is plain World functions with no Lua, described in [Characters](Characters.md#applying-a-description-character-runtime).
- **Conditions and table kinds** (AE-01.1): the condition *format* (parsing, describing) is `assets::condition`, evaluation is `gameplay::condition` (trait `Check`), so the editor's Asset Check can read conditions without `gameplay`. Data table kinds (`factions`, `abilities`, `effects`) are `project::table_kinds`, checked against `core::schema` (`docs/project/data-tables.md`).
- **`MechanismSystem`** (`crates/gameplay/src/mechanism.rs`, interactive props 2026-12-23): Mechanisms turn or slide their part or Model around a Pivot Attachment. The server moves the parts in `step` (a following device leaves them to replication, `system::is_following`); a prompt's `prompt_triggered` sends `ToggleMechanism`, served in `fire_events` with reach, lock, key and power checks. `Opened`/`Closed`/`StateChanged` fire on each side from the values it sees change, so floor-plan doors (generated per device) share the same events: `watched` lists Mechanisms and PlanOpenings, which also get `Close`/`Toggle`/`Lock`/`Unlock` (no `Open()`, since `PlanOpening.Open` is the ajar angle). `DoorSystem` (`doors.rs`) runs before it in `install`, so a locked door it refuses (`doors::Refused::Locked`, `mechanism::deny`) fires `Denied` in the same frame; a player holding the door's `KeyItem` unlocks it. Outside Play the editor poses Mechanisms with `mechanism::place` (the placed pose is the Openness, so Play starts there) and moves their Pivot with `set_pivot` (`PivotPlace`); its assembly inspector lists a selection's Mechanisms with `inside`, `label` and `moved`. `docs/scripting/api-gameplay.md` (Mechanisms).
- **Definitions**: the luau-lsp file still describes every service; `system::DESCRIBED_SYSTEM_*` lists what systems add, and `gameplay`'s `system_tests` check them against the installed systems.

## Development guidance

- A system uses only `script`'s public API (`axcenity_script::system`, the runtime methods documented "for game systems", `LuaInstance`, `lent_world`). If it needs more, make that one thing public on purpose.
- Systems step and hook in the order `install` adds them.
- A new gameplay feature goes in `gameplay` as a `GameSystem`, not into `script`.

## Testing

`crates/gameplay/src/*_tests.rs` (Debris, abilities, health, humanoids, tools, descriptions, dialogue, conditions, factions, system lists); `net/src/ability_tests.rs`; editor dialogue tests.

## Related documentation

`docs/architecture/game-systems.md` (the full trait and what each system hooks); [Scripting](Scripting.md); [Frame schedule](Frame-Schedule.md); [Characters](Characters.md)
