# AE program: feature expansion and production readiness roadmap

The central roadmap for Paul's brief of 2026-12-02, "Axcenity Engine — Comprehensive Feature Expansion and Production Readiness Program". It tracks every initiative **AE-01 to AE-18** (with numbered subphases such as AE-01.2) from assessment to acceptance. Future sessions update this file as work lands: status, decisions, test evidence and what is left.

**State:** Phase 0 (assessment and plan) done on `main` at `51d15fd`. **Paul approved the order and every recommended option of AE-D1 to AE-D14 on 2026-12-02 (03:36 UTC).** AE-00.1 is under way: steps 1 (property enums) and 2 (`PropertyInfo`) of [ADR-0059](../../../wiki/Architecture/Architecture-Decisions/ADR-0059-One-Schema-Of-Instance-Properties-In-Core.md) are built; moving the readers is next.

| File | What it holds |
|---|---|
| This file | Summary, the program table, the proposed order with sizes, decisions for Paul, how this reconciles with the existing roadmaps, the working rules, and the progress log |
| [inventory.md](inventory.md) | Deliverables 1–2: every feature in the brief, classified V/I/P/D/M/B/X with source, test and hand-check evidence |
| [assessment.md](assessment.md) | Deliverables 3–7, 10, 11: dependency map, overlap with other plans, technical debt, security risks, performance baselines, third-party licences, hardware and external services, and the verification matrix |

## 1. Summary

1. **Axcenity already has most of the engine-level pieces the brief lists, and few of the game-level ones.** Rendering, multiplayer transport and security, profiling, procedural terrain, accessibility basics, cameras and editor tooling are largely built and tested. What is missing is the layer games are made of: items and inventories, crafting, combat rules, progression and economy, match flow, squads and utility AI, adaptive audio, localization beyond a string table, runtime mods, and game updates. AE-01 is the largest and most valuable initiative.
2. **A large share of the brief is already owned by other plans**, and this program tracks those rather than duplicating them: the physics program (AP1–AP9: water, traversal, destruction, vehicles, cloth), the cross-platform plan (AXP2–AXP8: Android, iOS, VR), Axcenity Shield (bans, audit, signed builds), the engineering audit's R23–R29 (server parity, editor documents, metadata, assets at scale, game feel, shipping), and R19 (online services design). [assessment.md §2](assessment.md#2-existing-feature-overlap) maps each.
3. **Two pieces of engineering-audit debt should come first** because AE would multiply them: class metadata written in five places (R25) and seven hand-kept copies of editor documents and undo (R24). AE-00 builds the parts of those two that AE needs.
4. **Multiplayer has never run between two real computers.** AE-10's first job is that run (G13, MP7), because every multiplayer acceptance criterion in the brief depends on it.
5. **Several "evaluate" items are recommended against for now**: a separate Gameplay Designer workspace, an Audio Studio, a separate 2D runtime and 2D physics, GPU-driven drawing and virtual geometry (evaluated 2026-12-01), and full web support. Each has a revisit trigger.

## 2. The program

Status uses the inventory's codes for the initiative as a whole. Sizes: **S** about one PR, **M** two to four PRs, **L** five to ten, **XL** more or new hardware. They are rough sizes, not dates.

| ID | Initiative | Today | Size | Depends on | Owner and overlap |
|---|---|---|---|---|---|
| **AE-00** | Prerequisites: class schema table, editor `Document` trait, generated API declarations | M (planned as R24, R25) | L | — | This program, under R24/R25 IDs |
| **AE-01** | Advanced gameplay framework | P: Abilities, Effects, Tools, Health, quests, Teams, data tables exist; items, crafting, combat rules, progression, game modes missing | XL | AE-00.1 | This program; destruction via AP3 |
| **AE-02** | Advanced NPC intelligence | P: nav mesh, agents, perception, trees with decorators, PathService, NPCs on the server | L–XL | AE-01.1 (factions) | This program; traversal via AP2; R27 items EA05-08/-10/-11 |
| **AE-03** | Localization and internationalization | P: string table, TextKey, LocalizationService | L | — | This program |
| **AE-04** | Advanced audio production | P: buses, effects, meters, reverb zones, occlusion | L | — | This program; R26 EA04-18, EA05-13 |
| **AE-05** | Advanced camera framework | P: camera types, viewpoints, shake, collision, sequencer | M–L | — | This program |
| **AE-06** | Optimization and production diagnostics | I: Advisor, Asset Check, Profiler, crash logs exist | M | — | This program; extends, never replaces |
| **AE-07** | Advanced accessibility | P: text scale, contrast, reduced motion, remapping, focus navigation | M–L | AE-03, AE-04, AE-05 for captions and shake | This program |
| **AE-08** | Cross-platform expansion | D: AXP1 merged, AXP2–AXP8 outlined | XL | Paul's go for AXP2 | **AXP thread**; AE adds mobile dev tools (into AXP7) and the VR gameplay framework (after AXP4) |
| **AE-09** | Procedural world and level creation | P: PW1–PW8 terrain, scatter, biomes, roads, buildings | L | AE-01.6 (encounters, loot) for full slices | This program |
| **AE-10** | Multiplayer production readiness | I: full stack on one machine, Shield, ops endpoints; no two-machine run | L + hardware | PC, Mac, a second network | This program, finishing R23; Shield for enforcement |
| **AE-11** | Axcenity Online services | D: R19 O1–O9, C12 | XL + infrastructure | AE-10, AE-12, Paul's go per stage | This program as R19's build phase |
| **AE-12** | Game publishing and distribution | P: build profiles, installers, signing | L | — | This program (R19 O1, R28 EA09-07/-08) |
| **AE-13** | Runtime modding and UGC | M (sandbox, limits, signatures reusable) | L | AE-12 manifests | This program; Shield signatures |
| **AE-14** | Advanced rendering and scalability | I: most owned by finished perf/RT/GI work | L (selective) | AXP3/AXP5 for mobile and VR value | This program for lightmaps and adaptive quality; PI and RT threads otherwise |
| **AE-15** | 2D and 2.5D | M | L | AE-05 (ortho camera) | This program, later |
| **AE-16** | Web platform research | M (report only) | M | AXP3 | This program, later |
| **AE-17** | Developer ecosystem and onboarding | I: Learn, guides, templates, MCP, plugin API | M, continuous | — | This program and the guides thread; R28 EA09-01/-05 |
| **AE-18** | Official reference games | P: five genre templates | XL, incremental | Each game's systems | This program, one slice per wave |

## 3. Proposed implementation order

Ordered by: what multiplies debt first (AE-00), then the most-missing and most-depended-on systems (AE-01), then the work that unlocks multiplayer and shipping, then breadth. Initiatives inside one wave are independent and can run in parallel threads. Each subphase follows the workflow in section 6 and opens small PRs in merge order.

### Wave 1: prerequisites and the gameplay core

| Order | Subphase | What | Size |
|---|---|---|---|
| 1 | AE-00.1 | R25's `PropertyInfo` schema table and enum registry in `core`, read by `script`, `editor`, `project` and `net`, starting with the classes AE-01 adds and the existing gameplay classes (Ability, Effect, Tool, Inventory, Health) | L |
| 2 | AE-00.2 | R24's `Document` trait (save, dirty, close, project switch, undo stack) with the Data Table tab and the UI Designer's Strings tab as its first users | L |
| 3 | AE-00.3 | Script declarations generated beside new bindings (EA06-01) for every API AE adds | M |
| 4 | AE-01.1 | Hierarchical tags, stat definitions with modifiers and ordering, stacking policies, a shared condition type, factions with a relationship table, stable gameplay IDs, typed data-table kinds | M–L |
| 5 | AE-01.2 | Item definitions (typed data tables), item instances as server-held records, stacks, slots, weight, containers, transfer, drop and pickup, equipment slots, save/load, conservation tests, inventory UI kit components | L |
| 6 | AE-05.1–05.2 | Virtual cameras with priorities and blends over today's camera types; orthographic, top-down, side-scrolling, lock-on and spectator rigs | M |
| 7 | AE-01.4 | Damage types, resistances, armor, criticals, melee sweeps, pooled projectiles validated on the server (Shield 2b), AoE, targeting, team rules from factions, knockback hooks for AP2 | L |
| 8 | AE-01.6 | Game states, match timers, rounds, objectives, scoring, victory and defeat, spectator, waves | M |
| 9 | AE-01.5 | XP and levels, skill trees, unlocks, achievements (local, Steam later), currencies with transactions, shops, two-phase trades, weighted loot tables, rewards, reputation | L |
| 10 | AE-01.3 | Recipes, stations, timers, queues, unlocks, runtime placement with snapping, previews, validation, costs, ownership; damage hooks for AP3 | L |
| 11 | AE-01.7 | Typed table editors in the Data Table tab (items, recipes, loot, shops, abilities, game modes) with previews and validation; blocks and MCP tools | M–L |
| 12 | AE-18 slice 1 | Survival vertical slice v0 (single player, then LAN) proving AE-01's acceptance | M |

### Wave 2: intelligence, presentation and reach

Parallel tracks once Wave 1's AE-01.1 and AE-01.2 are in.

| Track | Subphases | Size |
|---|---|---|
| AI | AE-02.1 (blackboard, Lua leaf, memory, decision intervals, tree debugger) → AE-02.4 (nav profiles, links, costs, areas; jump and climb links with AP2) → AE-02.3 (squads, factions, avoidance, cover) → AE-02.2 (utility scoring; GOAP only if a reference game needs it) → AE-02.5 (schedules, distant-NPC levels) → AE-02.6 | L–XL |
| Localization and accessibility | AE-03.1 (fallback chains, substitution, plurals, formatting) → AE-03.2 (keys everywhere text is shown; RTL and CJK verified with bundled fonts) → AE-03.3 (CSV/JSON, extraction, statistics, pseudo-localization) → AE-03.4; then AE-07 (captions and subtitles, hold/toggle, CVD simulation, UI Designer checker, AccessKit bridge) | L + M–L |
| Audio | AE-04.1 (event assets, containers, voice limits and virtualization, streaming) → AE-04.4 (snapshots, ducking, loudness) → AE-04.2 (adaptive music) → AE-04.3 (surface footsteps, zones) → AE-04.5 | L |
| Cameras | AE-05.3 (rails, zones, framing, recoil) → AE-05.4 (previews, reduced-motion shake, split-screen assessment) | M |

### Wave 3: multiplayer, shipping and mods

| Track | Subphases | Size |
|---|---|---|
| Multiplayer | AE-10.1 first real two-machine run (PC + Mac; G13, MP7), then capacity curves, then AE-10.2 provider-neutral sessions (lobbies, readiness, parties, invites, reserved slots, spectators), AE-10.3 roles and a remote admin interface on Shield, AE-10.4 config file, readiness and metrics, backups, container image | L |
| Publishing | AE-12.1 server build target and CLI builds → AE-12.2 game manifests and channels (R19 O1) → AE-12.3 updates and DLC with rollback → AE-12.4 Steam and itch helpers | L |
| Mods | AE-13.1 manifests and resolution → AE-13.3 permissions and limits → AE-13.2 extension points → AE-13.4 server mod lists → AE-13.5 distribution | L |
| Diagnostics | AE-06.1/06.2 new rules (collision, materials, AI, replication) → AE-06.4 platform profiles → AE-06.5 report export (submission waits for AE-11) | M |
| Reference games | Arena shooter slice (AE-18 game 2) and RPG slice (game 3) | M each |

### Wave 4: worlds, services and rendering

| Track | Subphases | Size |
|---|---|---|
| Procedural | AE-09.2 rooms, corridors and dungeons with nav validation → AE-09.1 localized regeneration and debugging → AE-09.4 rivers, resources, POIs → AE-09.3 interiors and districts | L |
| Online (each stage on Paul's go) | AE-11.5 self-hosted recipe (O2, needs no website) → AE-11.1 `online` client and API v1 (O3) → AE-11.2 remote persistence → AE-11.3 matchmaking → AE-11.4 cross-server → AE-11.6 managed hosting design (O8–O9) with a measured cost document; AE-11.7 throughout | XL |
| Rendering | AE-14.1 lightmaps and lightmap UVs (for mobile and VR) → AE-14.2 adaptive per-feature quality → AE-14.4 planar reflections and portals evaluation | L |
| Racing slice | AE-18 game 4, once AP5 lands | M |

### Wave 5: new genres and platforms

AE-15 (orthographic camera already from AE-05; sprites, sprite animation, layers, tilemaps) with the mobile platformer slice once AXP2 runs on a phone; AE-08.6 VR gameplay framework and the VR slice once AXP4 runs; AE-16 web feasibility report and a minimal demo after AXP3.

**Continuous:** AE-17 (docs, Learn, onboarding) is part of every subphase's step 7, plus R28's EA09-01 and EA09-05 early in Wave 1 as small PRs.

## 4. Decisions for Paul

Approving the plan approves the recommended option of each. Any can be changed on its own.

| # | Decision | Options | Recommended | Why |
|---|---|---|---|---|
| AE-D1 | Phase order | (a) waves as in section 3, AE-00 first; (b) start AE-01 at once and do AE-00 later | **(a)** | AE-01 adds 15–30 classes and new editors; without AE-00 each is written five times and drifts (EA01-7, EA03-5) |
| AE-D2 | Item model | (a) definitions in typed data tables, instances as server-held records with stable IDs, Instances only for what is equipped or lies in the world (Tools stay as they are); (b) every item an Instance | **(a)** | Records make transactions, saves, conservation tests and remote persistence simple; 10,000 items as Instances would cost replication and memory |
| AE-D3 | Gameplay authoring | (a) typed table kinds and previews in the existing Data Table tab; (b) a new Gameplay Designer workspace | **(a)** | Brief: avoid new workspaces where an existing one serves; revisit if a kind needs a canvas |
| AE-D4 | Localization formats | (a) keep `strings.json`, add `{name}` and ICU-style plurals with ICU4X (Unicode-3.0 licence); (b) switch to Fluent | **(a)** | No migration; ICU syntax is what translators' tools know; Fluent stays an import option |
| AE-D5 | Screen reader bridge | (a) AccessKit in the player, on when the OS asks; (b) none | **(a)** | The only cross-platform Rust bridge; MIT/Apache |
| AE-D6 | Where reference games live | (a) small slices in this repository (`templates/` or `crates/samples/projects/`) with redistributable assets only (ADR-0058), larger art in a separate repository later; (b) all in a separate repository now | **(a)** | They double as integration tests run by `axcenity-test` |
| AE-D7 | Paid test infrastructure | (a) one small VPS (a small monthly cost, quoted to you before buying) for AE-10's internet runs and AE-11.5's cost measurements, only when AE-10.1 starts; (b) none, LAN and Tailscale only | **(a)** | The brief requires real-network and hosting-cost numbers; nothing is bought without your go |
| AE-D8 | Runtime mods | (a) off unless the game opts in; Luau and data only, no native code; per-mod permissions; mods run on a server only if its list allows them; (b) native plugins too | **(a)** | Safety; one runtime (ADR-0004) |
| AE-D9 | Online services scope | (a) build AE-11.5 (self-hosted recipe, O2) in Wave 4 without asking again, and ask before each of O3–O9; give a session read access to the website repository for its assessment; (b) ask before any AE-11 work | **(a)** | O2 needs no website or paid service; the brief requires approval for infrastructure and billing, which (a) keeps |
| AE-D10 | 2D | (a) no separate 2D runtime: sprites and tilemaps in the 3D renderer with an orthographic camera, 2D physics as rapier with locked axes (with the physics program); (b) a dedicated 2D runtime | **(a)** | Brief and policy both say not without measured need |
| AE-D11 | Web | (a) a feasibility report after AXP3, settling Luau on WebAssembly first; (b) now | **(a)** | Luau's C++ build for wasm is the blocker; policy defers web |
| AE-D12 | "Low-end" hardware | (a) the AXP1 small-GPU limits profile plus the MacBook as the low end until a feature's acceptance needs a real low-end PC, then ask; (b) buy or borrow one now | **(a)** | No cost until needed |
| AE-D13 | Demo translations | (a) machine translation for the demo's Arabic and Japanese, labelled as such; (b) human translators | **(a)** for the demo | The acceptance criterion tests the engine, not the translation |
| AE-D14 | Threads | (a) this thread runs AE-00 and AE-01 in order; the coordinator opens parallel threads for Wave 2's tracks once AE-01.2 lands; (b) one thread for everything | **(a)** | Faster without stepping on files; Wave 2 tracks share few files |

Paul's existing rules stay in force: PRs open in merge order and stay conflict-free, PaulJanota assigned, GitHub Actions only for releases and Paul told before any release run, benchmarks one at a time through the coordinator.

## 5. How this reconciles with the existing roadmaps

- **Competitive roadmap** (`docs/research/competitive-development-roadmap.md`): its section 12 gets row 30 pointing here. Its rows 21–29 (engineering audit) stay the owners of their items; where AE needs one of them, the AE subphase names the R item and finishes it under that ID (AE-00 is R24/R25 work, AE-10 finishes R23, AE-12/AE-17 finish R28's rows).
- **R19 online services**: AE-11 is its build phase. O1 is built in AE-12.2–12.3, O2 in AE-11.5; O3–O9 keep their IDs and their "Paul says go" gate.
- **R20 / AXP**: AE-08 is tracked here and owned by the cross-platform thread. Two additions go to that thread as proposals, not built here: mobile developer tools in AXP7 and the VR gameplay framework after AXP4.
- **Physics program (AP0–AP9)**: owns water, swimming, character traversal, destruction, force volumes, vehicles, cloth, soft bodies. AE consumes: AP2 movement states (knockback, nav links), AP3 damage hooks (construction), AP5 vehicles (racing slice).
- **Shield**: owns enforcement, bans, audit, signed builds and rule bundles. AE-10.3, AE-12.2 and AE-13.3 reuse them.
- **Multiplayer readiness (MP0–MP7) and G13**: MP7 and G13 become AE-10.1's first runs. MP6b/MP6c stay Paul's call.
- **Gap analysis (G1–G16)**: all done or owned except G13 (above).
- **Procedural worlds (PW1–PW8)**: AE-09 builds on them; the PW8 voxel decision stays with its benchmark.
- **Development policy**: AE respects "desktop first" (mobile, VR and web work stays inside AXP's approved phases), "no infrastructure before needed" (AE-D7, AE-D9) and "correctness before features" (AE-00, and each subphase fixes known bugs in its area before adding to it).

## 6. How each subphase is run

From the brief's section 23, applied to this repository:

1. **Investigate**: the subphase's inventory rows, every *verify* mark, the wiki page and ADRs for the system ([AGENTS.md](../../../AGENTS.md)), open PRs and other threads touching the same files.
2. **Design**: a short design section added to this folder (one file per initiative when it starts, such as `ae-01-gameplay.md`) with the architecture, reuse, files, data formats, public API, editor workflow, dependencies, security, performance, compatibility and alternatives. A significant architectural choice gets an ADR in `wiki/Architecture/Architecture-Decisions/`.
3. **Approval**: asked only for the brief's list (major architecture, new core dependencies, breaking APIs, significant UI changes, saved-project changes, external infrastructure, paid services, licensing, expensive defaults, removals). Routine choices inside an approved design go ahead.
4. **Implement**: small PRs, one concern each, opened in merge order against `main`.
5. **Verify**: [assessment.md §8](assessment.md#8-verification-matrix-applies-to-every-subphase); nothing claimed that didn't run.
6. **Usability**: a beginner walk-through in the PR.
7. **Document**: topic docs, API docs, wiki, samples, release notes, known limitations, and this file's progress log.
8. **Review**: the PR body lists what was built, files, tests run and results, performance before and after, security notes, limits, hand checks needed and next steps.

A subphase is **done** only when its acceptance criteria pass, or the outstanding verification is named in the progress log.

## 7. Progress log

| Date | Item | Result | Evidence |
|---|---|---|---|
| 2026-12-02 | Phase 0 | Inventory, gap analysis, dependency map, overlap, debt, security, baselines, licences, hardware, order and decisions written; nothing built or run | This folder; base `main` `51d15fd` |
| 2026-12-02 | Approval | Paul approved the plan with all recommended defaults (AE-D1 to AE-D14) | Decision card in the project thread, 03:36 UTC |
| 2026-12-02 | AE-00.1a | One list of property enums: `core::schema::PROPERTY_ENUMS` (22 enums), read by scripts and the editor; `World::set_property` and world files refuse bad items. ADR-0059 records the schema steps (enums, `PropertyInfo`, readers) | `schema_tests`, `world_file` and `joint_tests` tests; core, project, script and gameplay suites pass in the cloud |
| 2026-12-02 | AE-00.1b | `PropertyInfo` (`schema::properties`, `property`): default, enum items, motion, script read-only reason; read-only rules of stored properties moved from `script` and `gameplay` into `schema::SCRIPT_READ_ONLY` | `schema_tests`; core, script, gameplay and player suites |
| 2026-12-02 | AE-01 design | [ae-01-gameplay.md](ae-01-gameplay.md): AE-01.1's shared foundations (tags, stats, stacking, conditions, factions, IDs, table kinds); Decision S (stats) asked | Design only |
| 2026-12-02 | AE-01.1 tags | Hierarchical tags: `tag_is_under`, `World::tagged_under`, Lua `HasTagUnder` and `GetTaggedUnder`; `BlockedByTags` matches hierarchically | core, script and gameplay tests |
| 2026-12-02 | AE-01.1 conditions | `gameplay::condition` (`all`, `any`, `not`, `tag`, `attribute`; parsed once, says why not) and `GameplayService:Check` on both sides | gameplay condition tests, incl. one through Lua |
| 2026-12-02 | AE-01.1 factions | `factions` data table, `Faction` attribute or Team `Faction`, `FactionService` (`GetFaction`, `GetRelation`, Scripts-only `SetRelation`, replicated through Teams' `FactionRelations`); condition leaves `faction` and `relation`; Ability `Requires`; `PROTOCOL_VERSION` 22 | gameplay faction, condition and ability tests, incl. Lua on both sides |
| 2026-12-02 | AE-01.1 stats | `gameplay::stats` on Decision S1 (recommended; built while the card is open): lasting Effects are modifiers, current = (base + Adds) × Multiplies, base saved as `<name>Base` while modified; `GetStatBase`, Scripts-only `SetStatBase`; other writes fold into the base | gameplay stats tests (both removal orders, costs under a buff, override, saved base) and a Lua test |
| 2026-12-02 | AE-01.1 stacking | `Effect.StackPolicy` (Refresh, Extend, Independent, Strongest; `EffectStackPolicy` in `core::schema`), `Override` operation, `Effect.Source` with `ApplyEffect(effect, source)` and `RemoveEffectsFrom`; `PROTOCOL_VERSION` 23 | gameplay test of every policy, Override and sources over time |
| 2026-12-02 | AE-01.1 table kinds | Tables say a `kind` (`factions`, `abilities`, `effects`; `project::table_kinds`, read from `core::schema`); a `condition` column type (format in `assets::condition`); New table ▸ kind in the Data Table tab, its problems shown there and as Asset Check's *Data table* findings | project table-kind and Asset Check tests, assets condition tests, editor test of a new abilities table saved with its kind |
| 2026-12-02 | AE-01.1 sample | `crates/samples/projects/gameplay-foundations`: typed factions, abilities and effects tables; an ability from a row with a `Requires` condition, faction targeting, a truce, a hierarchical Status tag, stats under Add and Multiply, Strongest stacking and `RemoveEffectsFrom` | 8 game tests (`axcenity-testing`), project test that its tables check clean, sample-walking tests (load, round trip, blocks) |
| 2026-12-02 | AE-01.1 gameplay IDs | `GameplayService:FindById(id)` over a `GameplayId` string attribute, with a per-runtime index checked on each hit (`gameplay::gameplay_id`); AE-01.1 complete | gameplay tests (found again after moves, removals and a changed ID; Lua on both sides), a game test in the sample |
| 2026-12-02 | AE-01.2 design | [ae-01-items.md](ae-01-items.md): `items` table kind, records in a `core::ItemStore`, `ItemContainer`, ItemService transactions, players' `ItemRequest`s, replication only to who may see, saving, UI kit grid, 7 PRs; no decision needed (follows AE-D2) | Design only |
| 2026-12-02 | AE-01.2 records | `core::items` (`ItemStore` on the World, `ItemRecord`, `ItemId` counter; a destroyed container's records counted as lost), the `items` table kind and its check, item records saved with world state in slots | core item store tests, project items-kind test, save round trip (restore empties a container emptied since; the counter never goes back) |
| 2026-12-02 | AE-01.2 ItemService | `ItemContainer` (Slots, MaxWeight, Accepts), `gameplay::items` transactions (Give, Take, Move, MoveAll, Split, Swap, durability and attributes) and `ItemService` with reads and `Changed`; a ledger; `PROTOCOL_VERSION` 24 | gameplay item tests incl. 5,000 seeded random operations keeping given − taken = held (+ lost), limits and unique IDs; Lua on both sides |
| 2026-12-02 | AE-01.2 network | Item records to the devices that may see them (`net::item_sync`, `Message::Items`: own containers and `Public` ones, per-player revisions, streaming), `ItemContainer.Public`, game systems' requests (`MessageKind::Request`, `GameSystem::requested`) and ItemService `RequestMove`/`RequestSplit`/`RequestSwap` with `RequestRefused`; `Changed` follows store revisions; `PROTOCOL_VERSION` 25. Per-UserId saving of players' containers moved to a later PR | net `item_sync_tests` (two players see only their own and Public records; a forged request for another's or a server-only container changes nothing; un-Public empties on devices), gameplay request tests (reach 12 studs, ownership, malformed requests), store revision test |
| 2026-12-02 | AE-01.2 kept items | `ItemContainer.SaveWithPlayer`: a Player's container kept in `players/<UserId>.json` by name (`Saves::player_items`); PlayerSetup ItemContainers copied into each joining Player before `PlayerAdded` (`GameSystem::player_joining`); kept items back with new IDs, `restored` in the ledger; `PROTOCOL_VERSION` 26 | save round trip test; gameplay rejoin test (back before `PlayerAdded`, a script-made Bank before its first Give, unique IDs, ledger); net `two_players_items_come_back_after_the_server_restarts` |
| 2026-12-02 | AE-01.2 drop and pickup | `gameplay::world_items`: `ItemService:Drop`/`Pickup` (a world item is a Model with a `Handle`, a `Pickup` prompt and a Public `WorldItem` container: the record moves, nothing made or lost), the prompt picks up for the player, `RequestDrop`/`RequestPickup` checked on the server. Tool items in hand moved to equipment | gameplay drop/pickup tests (balance, errors, request drop 3 studs ahead, pickup in and out of reach, prompt); net test (a world item's record on every device; pickup out of reach refused) |
| 2026-12-02 | AE-01.2 equipment | `gameplay::equipment`: `ItemContainer.EquipmentSlots` (one item per slot by `EquipSlot`), `ItemService:Equip`/`Unequip`/`GetEquipped`, `RequestEquip`/`RequestUnequip`, `Requires` checked against the holder (Model or Player's character), `Stat.<name>` Add modifiers (`stats::Source::Item`) and Tool templates in hand, followed by the server each round; `PROTOCOL_VERSION` 27 | gameplay equipment tests (slots, swap, refusals change nothing, Requires, holder), ItemService test (Strength +5/+2, Tool in hand with CanBeDropped off, a respawned character wears them again, unequip removes both), net test (own equip reaches the device; forged equip into another's equipment and a Move into equipment refused) |
| 2026-12-02 | AE-01.2 starting items and OpenFor | `ItemContainer.StartingItems` (`gameplay::starting_items`: given on the server when empty, after kept items, to later copies too, once per container; problems as Output warnings), `ItemService:OpenFor`/`CloseFor` (`ItemStore::opened`: the player's device gets the records and their requests may use it from anywhere); `PROTOCOL_VERSION` 28 | gameplay parse and seeding tests (stacks, partial gives, not refilled, clones seeded), ItemService test (PlayerSetup Backpack kit, seeded before the first Script, request refused until OpenFor, CloseFor), net test (opened container reaches only that player's device and empties on close) |
| 2026-12-02 | AE-01.2 item Asset Check | Asset Check reads the items the world names: `StartingItems` entries and `Tool.Item` must be rows of a data table (broken dependency; Clear not offered for a list), an unreadable list is an invalid reference; the list parser moved to `core::items::parse_item_list` so `project` reads it too | project `asset_check_finds_items_the_world_names_that_arent_there`; gameplay starting-items tests unchanged |
| 2026-12-02 | AE-01.2 items sample | `crates/samples/projects/items`: gear and potions items tables, a hero's Backpack and Equipment and a Public chest with `StartingItems`, a Sword Tool template, Drink and Gear abilities that use ItemService, the chest's Take all prompt; `gameplay::items_bench` (`bench_item_moves`, ignored, for the benchmark PC: 100 players × 40 records, 17 moves a frame plus the script step) | 9 game tests (`axcenity-testing`), project tests that its tables check clean and Asset Check finds nothing, sample-walking tests (load, blocks round trip); the bench's small run as a plain test; no bench numbers yet |
| 2026-12-02 | AE-01.2 item grids | `ItemGrid` (Paul's choice: drawn by the UI): `ui::item_grid` draws a container's cells from the device's records (`core::items::ItemView`, `grid_cells`), `::slot`/`::count`/`::fill`, rarity borders, an equipment container's named slots; drag between grids (`UiEvent::ItemDropped`, `gameplay::item_dropped`) fires `ItemDropped` and asks for Equip, Unequip, Swap or Move; `Container`/`ContainerName`/`MovesItems`; Insert ▸ ItemGrid and ItemContainer (StarterPlayer takes one); `PROTOCOL_VERSION` 29 | gameplay `item_grid_tests` (binding, looks, cells, each drop's request, MovesItems off), ui `item_grid_tests` (cells laid out, drag and drop event), editor-tools places test, editor insert-by-place test |
| 2026-12-02 | Decision S | Paul chose S1 (stats over attributes), as built in #713 | Decision card |
| 2026-12-02 | AE-00.1a | One list of property enums: `core::schema::PROPERTY_ENUMS` (22 enums), read by scripts and the editor; `World::set_property` and world files refuse bad items. ADR-0059 records the schema steps (enums, `PropertyInfo`, readers) | `schema_tests`, `world_file` and `joint_tests` tests; core, project, script and gameplay suites pass in the cloud |
