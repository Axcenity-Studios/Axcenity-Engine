# AE-01 Gameplay framework: design

Part of the [feature expansion program](README.md). Evidence for what exists is in [inventory.md](inventory.md#ae-01-advanced-gameplay-framework); this file is the design, written before each subphase's code (workflow step 2). Decisions Paul already made: AE-D2 (items are server-held records, not Instances), AE-D3 (the Data Table tab grows typed table kinds; no separate Gameplay Designer).

**State (2026-12-02):** AE-01.1 designed; hierarchical tags, conditions, factions and Ability `Requires` built (PRs 1 to 3); stats on S1 in PR 4 (Paul chose S1 on 2026-12-02); stacking policies, `Override` and `Source` in PR 5; typed table kinds and the `condition` column in PR 6; the `gameplay-foundations` sample in PR 7; `GameplayService:FindById` (section 6) in PR 8, which finishes AE-01.1 (item record IDs are AE-01.2's). AE-01.2 is designed in [ae-01-items.md](ae-01-items.md). The choices that need Paul are marked **Decision**.

## Principles

- **Extend, don't fork.** Tags stay `World` tags, conditions read attributes and tags, factions build on Teams, item and recipe definitions are data tables, every service is a `GameSystem` in `gameplay` ([architecture/game-systems.md](../../architecture/game-systems.md)), and every class and enum is declared once in `core` ([ADR-0059](../../../wiki/Architecture/Architecture-Decisions/ADR-0059-One-Schema-Of-Instance-Properties-In-Core.md)).
- **The server decides.** Anything that changes stats, items, money or progress runs in Scripts on the server; ClientScripts read replicated state and ask through the existing request paths (as `Ability:Activate` does), so Shield's checks apply.
- **Scripts keep working.** New behaviour is opt-in: a game that never uses stats or factions sees no change.

## AE-01.1 Shared foundations

### 1. Hierarchical tags

Tags stay flat strings on Instances (`World::add_tag`, CollectionService). A dot makes a hierarchy by convention: `Status.Stunned` is under `Status`.

- `core`: `World::has_tag_under(id, "Status")` is true for `Status` itself and any `Status.*` tag; `tagged_under(prefix)` lists them. One helper `tag_is_under(tag, prefix)` decides, so `Status.Stunned` isn't under `Stat`.
- Lua: `instance:HasTagUnder("Status")`, `CollectionService:GetTaggedUnder("Status")`. `HasTag` stays exact, so no script changes meaning.
- Abilities' `BlockedByTags` and conditions (below) match hierarchically: `BlockedByTags = "Status"` blocks a stunned or frozen holder. Only tags with dots are affected, and no sample uses one.

### 2. Stats and modifiers

Today an Effect writes its change into a number attribute and undoes it by subtracting or dividing when it ends. With an Add and a Multiply on the same attribute, the undo order changes the result, and per-source removal can't be exact.

**Decision S (recommended: S1).**

- **S1: Stats over attributes.** A stat is a number attribute whose *base* the gameplay system keeps. Scripts read the attribute as today (`model:GetAttribute("Strength")`), which is the *current* value. `model:SetStatBase(name, value)` and `GetStatBase(name)` change the base. Lasting Effects become modifiers on it rather than writes. Current = clamp(Override if any, else (base + sum of Adds) × product of Multiplies), in that fixed order, recomputed whenever a modifier comes or goes. The base is saved as a `<name>Base` attribute next to it only while a modifier is active, so a world saved mid-effect loads the same. Optional `stats` table kind (name, min, max, default, rounding) gives limits and defaults.
- **S2: a `Stat` Instance per stat** (Base, Value read-only, Min, Max) inside the Model, like Health. This is clearer in the Explorer, but scripts must change from `GetAttribute` to `model.Stats.Strength.Value`, and a character holds dozens of Instances.
- **S3: keep today's write-and-undo.** It costs nothing, but stacking order stays wrong and AE-01.4's armour and resistances can't be exact.

Built in PR 4 on S1, the recommended option, while the decision was open. Writes from elsewhere (costs, damage, `SetAttribute`) while modifiers are on a stat change its base by what gives that value under the same modifiers, so nothing that worked with write-and-undo breaks. A Health's `Health` is not a stat: damage and heals change it, so a lasting Effect on it is still made and undone. The `stats` table kind's limits come with PR 6. Effects keep `Operation` (Add, Multiply) and gain `Override` in PR 5, beside the stacking policies (the stats code already applies an override). Health's `Health`, `MaxHealth` and an Avatar's `WalkSpeed` are stats with a property as their current value, so a speed buff and a slow combine correctly.

### 3. Stacking policies

`Effect.StackPolicy` (a new enum in `core::schema`):

- `Refresh`: one copy, each stack does it again, and Duration starts over. This is today's behaviour and the default.
- `Extend`: one copy, and each application adds Duration.
- `Independent`: each application is its own copy with its own timer, up to MaxStacks.
- `Strongest`: copies of the same Name don't add. The largest Amount applies, and the others wait.

`Effect.Source` (an Instance, set by `ApplyEffect`'s optional second argument) lets `model:RemoveEffectsFrom(source)` take back one source's modifiers.

Built in PR 5. `Independent` caps copies at MaxStacks and restarts the oldest when full; `Strongest` keeps every copy (MaxStacks doesn't cap it) and weighs them by the size of an Add, the distance of a factor from 1, or an Override's value. Refresh and Extend hand the copy to the latest source. `EffectStackPolicy` is in `core::schema` (ADR-0059), so this PR also carries #704 and #707.

### 4. Conditions

One condition type, shared by recipes, shops, quests, abilities, dialogue and AI. Its data form is JSON, in a data table `condition` column or a string property:

```json
{ "all": [
  { "tag": "Status.Stunned", "not": true },
  { "stat": "Level", "atLeast": 5 },
  { "item": "wood", "count": 10 },
  { "relation": "Hostile", "toward": "Bandits" }
] }
```

- `all`, `any` and `not` nest. The leaves are `tag` (hierarchical), `stat` or `attribute` with `atLeast`/`atMost`/`equals`, `item` with `count` (after AE-01.2), `faction` (membership), `relation` with an optional `toward` (built in PR 3 as two leaves, so membership and regard read plainly), and `quest` with `state`.
- `gameplay::condition` parses once (`Condition::parse`, errors name the bad leaf) and evaluates against a subject Model and an optional other Model. Lua: `GameplayService:Check(condition, subject, other?)` returns `true`, or `false` and the first failing leaf in words. Ability gains `Requires` (a condition) beside `BlockedByTags`.
- The Data Table tab gets a `condition` column type that checks the JSON as you type.

### 5. Factions

- A `factions` table kind: one row per faction, one `enum` column per other faction with `Friendly`, `Neutral` and `Hostile`. A missing cell is Neutral, and a faction is Friendly to itself.
- A Model's faction is its `Faction` attribute, else its Player's Team's `Faction` property (a new Team property, empty by default).
- `FactionService:GetRelation(a, b)` takes faction names or Models. `SetRelation` (Scripts) changes one direction of a pair while the game runs. Changes replicate as JSON in the Teams service's `FactionRelations` attribute (FactionService isn't an Instance, so it can't hold attributes; Teams is in every world and already replicates).
- Until PR 6 adds table kinds, the faction table is the data table named `factions`.
- AE-01.4's team-damage rule reads it (Hostile can hurt; Friendly can't unless the game says so), replacing the Arena template's script rule. AE-02.3's AI reads it for targets.

### 6. Stable gameplay IDs

Instance IDs change between runs, so a reference that must survive saves and server moves needs its own ID.

- Items, recipes and loot are **table rows**, named by row key (`sword`): stable already.
- Item instances (AE-01.2) are **server records** with a 64-bit ID from a per-world counter, saved with the world (AE-D2).
- Instances that game data names (a shop NPC, a chest) are found by **tag** or by a `GameplayId` string attribute, read through `GameplayService:FindById(id)` from an index the system keeps. No new Instance field is needed.

### 7. Typed table kinds (groundwork for AE-01.7)

A data table may say `"kind": "items"` (or `recipes`, `loot`, `shops`, `stats`, `factions`, `abilities`, `effects`). A kinds list says each kind's columns and checks. The Data Table tab offers New table ▸ *kind* with the columns made, and Asset Check reports a table that breaks its kind. A table with no kind is unchanged. This subphase builds the list and the check; the friendlier editors are AE-01.7.

**As built (PR 6):** the list is `project::table_kinds`, not `gameplay`, because Asset Check (`project`) mustn't depend on `gameplay`; it reads properties from `core::schema` (ADR-0059). The condition *format* (parse, describe) moved to `assets::condition` for the same reason; `gameplay::condition` keeps evaluation (trait `Check`) and re-exports the types. The kinds built are `factions`, `abilities` and `effects`, the ones something reads today; `stats`, `items`, `recipes`, `loot` and `shops` come with the subphases that read them (`stats` has no limits to check yet). Any table may have `condition` columns, checked wherever they are.

### Files and APIs

| Piece | Where |
|---|---|
| Tag helpers | `core/src/world.rs` (`has_tag_under`, `tagged_under`), `script/src/collection.rs` |
| Stats, modifiers, stacking | `gameplay/src/stats.rs` (new), `ability.rs` (Effects as modifiers), `core/src/class.rs` (Effect `StackPolicy`, `Source`; Team `Faction`), `core/src/schema.rs` (enums) |
| Conditions | `gameplay/src/condition.rs` (new), `GameplayService` in `gameplay/src/gameplay_service.rs` (new) |
| Factions | `gameplay/src/faction.rs` (new), `FactionService` |
| Table kinds | `assets/src/data_table.rs` (`kind`, `condition` column), `assets/src/condition.rs` (the format), `project/src/table_kinds.rs` (new), `project/src/validate.rs` (Asset Check), editor `data_table.rs` |
| Docs | `docs/scripting/api-gameplay.md` (new), `api-abilities.md`, `project/data-tables.md` |

### Network, saves and compatibility

- Stats, Effects and relations replicate as properties and attributes. There are no new message kinds.
- World files gain new properties with defaults that equal today's behaviour. A world without them loads unchanged, and `FORMAT_VERSION` doesn't change.
- New classes and properties raise `net::PROTOCOL_VERSION` once per PR that adds them.

### Performance

- Stats are recomputed only when a modifier comes, goes or the base changes: no per-frame work.
- Conditions are parsed once and cached by text.
- Acceptance: the `abilities` sample and S10k frame times stay within noise. They're measured with the PC queue's next window, not in the cloud.

### Security

Conditions and table kinds are data only, with no Lua. FactionService's and stats' setters are Scripts-only (`sides`). A ClientScript can't change a base or a relation.

### Tests

Unit tests per module. Gameplay tests for stacking order (Add then Multiply removed in either order gives the base back exactly), every stacking policy, and condition leaves. Net tests that a client can't change bases or relations. A sample `crates/samples/projects/gameplay-foundations` with game tests.

### Order of PRs

1. Hierarchical tags (core, script, Abilities). No decision needed.
2. Conditions and `GameplayService:Check`, and Ability `Requires`.
3. Factions and `FactionService`, and Team `Faction`.
4. Stats and modifiers (after Decision S), and Effects onto them.
5. Stacking policies and `Source`.
6. Table kinds, and the `condition` column.
7. The sample, docs and wiki.
8. `GameplayService:FindById` (section 6; left out of this list at first).
