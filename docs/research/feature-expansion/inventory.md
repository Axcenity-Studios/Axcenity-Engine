# AE program: capability inventory and gap analysis (Phase 0)

Every feature Paul's AE brief names, checked against `main` at `51d15fd` (2026-12-02, after Shield Phase 9). This is deliverables 1 and 2 of Phase 0. The roadmap that uses it is [README.md](README.md); dependencies, overlap, debt, security, baselines, licences and hardware are in [assessment.md](assessment.md).

**Method.** Read the code, the topic docs, the ADRs and the existing research (engineering audit of 2026-12-01, Shield, AXP, PW, MP, R19), checked the merge history from #565 to #697, and searched every crate for each feature. Nothing was built or run for this inventory. Where a row says a test exists, the test file was found, not run here; the engineering audit's runs and the PR records are the evidence that it passes. Rows marked *verify* were not settled by reading and are the first thing that subphase's Investigate step checks.

## Status codes

| Code | Meaning (the brief's classification) |
|---|---|
| **V** | Fully implemented and verified |
| **I** | Implemented but requiring improvement |
| **P** | Partially implemented |
| **D** | Designed but not implemented |
| **M** | Missing |
| **B** | Blocked by another system |
| **X** | Unnecessary or strategically inappropriate |

Evidence: **S** source only, **T** automated tests in the repo, **H** hand-validated on a real machine (named), **—** none. "Owner" names an existing plan or thread that already owns the item, so the AE program tracks it rather than building it again.

## AE-01 Advanced gameplay framework

What exists is a set of Roblox-style building blocks moved into the `gameplay` crate by L7 ([architecture/game-systems.md](../../architecture/game-systems.md)): Abilities and Effects, Tools and Inventories, Health and Avatars, dialogues and quests, Debris, PathService, plus Teams, SpawnPoints, leaderstats, SaveService player data, data tables and Shield's ledger. There is no item model, no combat model beyond Health, and no match or progression model.

### AE-01.1 Shared gameplay foundations

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Gameplay tags | I | S, T: `core/src/index.rs` (class and tag index, M2), `script/src/instance.rs` | Flat string tags on any Instance; no hierarchy (`Status.Stunned` matching `Status`), no tag queries beyond has/get |
| Entity identifiers | I | S, T: generational arena IDs (ADR-0002), net IDs, `ax://` asset IDs, world refs by `[name, nth]` (#616) | No stable per-object ID that survives save/load and server moves, which items, quests and persistence will need (*verify* what Collaborate's journal uses) |
| Gameplay events | I | S, T: signals, BindableEvents, NetworkEvents, `fire_events` in `GameSystem` | No shared gameplay-event bus keyed by tag; each system fires its own |
| Attributes and statistics | I | S, T: Instance attributes, `Health` | Attributes are untyped values; no base/current split, no stat definitions |
| Attribute modifiers | I | S, T: `Effect` `Operation` Add/Multiply, `gameplay/src/ability_tests.rs` | No ordering or priority between modifiers, no per-source removal beyond the Effect itself |
| Status effects | V | S, T: `Effect` Duration/Period/GrantsTags ([api-abilities.md](../../scripting/api-abilities.md)), `net/src/ability_tests.rs` | Replicated; server-run |
| Effect stacking rules | I | S, T: `MaxStacks` (refreshes duration) | No independent stacks, per-source stacks, or "strongest wins" |
| Cooldowns | V | S, T: `Ability.Cooldown`, behavior-tree Cooldown (#656) | |
| Conditions and requirements | P | S, T: `Ability.BlockedByTags`, `CostAttribute` | No general condition type reusable by recipes, shops, quests and AI |
| Teams | V | S, T: `Teams` service, `TeamColor`, `AutoAssignable`, team spawns ([api-character.md](../../scripting/api-character.md)) | |
| Factions and relationships | M | — | Team damage rules exist only in the Arena template's script |
| Data-driven configuration | I | S, T: data tables `assets/data/*.data.json`, Data Table tab, `DataService` ([project/data-tables.md](../../project/data-tables.md)) | Untyped columns; no schema per table kind, no references between tables |

### AE-01.2 Inventory and items

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Carried tools, hotbar, equip/unequip | V | S, T: `core/src/tool.rs`, `gameplay/src/tool_system.rs`, `ui/src/hotbar.rs`, `gameplay/src/tool_tests.rs`, `player/src/tool_tests.rs` | Items are Tools (equippable Instances) only |
| Item definitions, unique instances, stacks, slots, weight and capacity, categories, rarity, durability | M | — | |
| Containers, storage, transfer, drop and pickup | M | — | |
| Equipment slots (gameplay) | M | — | Character Studio's garments are cosmetic, not gameplay equipment |
| Filtering, sorting, inventory UI components | M | — | The UI kit (Theme, components) is the base to build them on |
| Save/load of items | P | S, T: SaveService player data (scalars), world state in slots ([architecture/saves.md](../../architecture/saves.md)) | No item format; per-UserId data on servers exists |
| Server-authoritative operations, no duplication | P | S, T: Shield ledger finds copies by a game-chosen id attribute and limits currency gain rates (`docs/architecture/shield.md`, Phase 2c) | Detection after the fact, not transactions. A real item API removes the need for most of it |

### AE-01.3 Crafting and construction

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Recipes, ingredients, stations, timers, queues, unlocking | M | — | |
| Runtime building placement, grid snapping, previews, validation, costs | M | S: editor-only snapping and building tools ([editor/building.md](../../editor/building.md)) | The editor's placement code is egui-side; the runtime needs its own in `gameplay` |
| Ownership and permissions | M | S: network ownership exists (`net/src/ownership.rs`) but is physics ownership, not gameplay ownership | |
| Upgrade and repair hooks | M | — | |
| Structural destruction | B | Owner: advanced physics program AP3 | Construction exposes damage hooks; AP3 owns fracture and collapse |

### AE-01.4 Combat

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Health, damage, healing, regeneration | V | S, T: `gameplay/src/health.rs`, `health_tests.rs`, player `health_tests.rs` | |
| Invulnerability states | V | S, T: `Invulnerable`, ForceFields | |
| Death and respawn | V | S, T: Players, SpawnPoint, `RespawnTime`, `player/src/spawn_tests.rs` | |
| Damage categories, resistances, armor, critical hits | M | — | |
| Melee hit detection | P | S: the Arena template's `Arena.server.lua` (Reach check); Touched events | No engine hitbox or sweep abstraction |
| Projectiles | M | S: physics raycasts and parts | No projectile abstraction (pooled, server-validated, lag-compensated) |
| Hit validation in multiplayer | V | S, T: Shield 2b hit validation with lag compensation, `net/src/shield_hit_tests.rs`, `ShieldService:ValidateHit` | Reusable directly by the combat framework |
| Area of effect, target selection | M | S: physics overlap queries exist | |
| Team damage rules | P | Template script only | Needs factions (AE-01.1) |
| Knockback integration | P | S: impulses on parts | Character knockback belongs with AP2's movement state |

### AE-01.5 Progression and economy

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Experience, levels, skill trees, unlockable abilities | M | — | Abilities can be added at run time; nothing tracks unlocks |
| Achievements | M | — | Steam achievements are EA09-09 (R28, open) |
| Currencies | P | S, T: `leaderstats` values, Player attributes; Shield ledger gain limits | No currency definition or transaction API |
| Shops, buy/sell, trading | M | — | Shield notes trades are checked per side, not as one exchange |
| Weighted loot tables, rewards | M | — | |
| Reputation and factions | M | — | |
| Progression persistence | I | S, T: SaveService player data per UserId on servers | Scalars only; no schema or migration per game |

### AE-01.6 Game modes

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Team assignment, spawn management, respawn rules | V | S, T: see Teams and SpawnPoint above | |
| Objectives | P | S, T: quest objectives (Phase 77, `gameplay/src/quest.rs`) | Single-player oriented |
| Scoring and leaderboard UI | P | S, T: `leaderstats`, in-game leaderboard (`ui/src/leaderboard.rs`) | No persistent or cross-session leaderboard |
| Game states, match timers, rounds, victory and defeat | M | S: the Arena template does it in Lua | |
| Spectator mode | M | — | Needs AE-05 cameras |
| Encounter and wave spawning | M | — | |

### AE-01.7 Gameplay authoring tools

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Data Table tab (grid, search, column filter) | V | S, T: `editor/src/data_table.rs`, `editor/src/app/data_table_tests.rs` | The natural home for items, recipes, loot and shops |
| Dialogue and quest authoring | V | S, T: graph editor, `editor/src/app/dialogue_tests.rs` | |
| Item, recipe, equipment, loot, economy and game-mode editors | M | — | |
| A dedicated Gameplay Designer workspace | X (recommended) | — | Extend the Data Table tab with typed table kinds and previews instead; decision AE-D3 |

## AE-02 Advanced NPC intelligence

What exists ([architecture/navigation.md](../../architecture/navigation.md)): one shared grid nav mesh rebuilt on a worker (M13), NavigationAgent with paths, steering detours and patrol splines, perception of every player (#644), behavior trees as graph assets with Selector, Sequence, conditions, Move To, Chase Player, Wait, and the decorators Inverter, Cooldown, Repeat, Attribute Is?, Set Attribute (#656), PathService for scripts (#651), and NPCs running on the dedicated server (#643).

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Blackboard | P | S, T: agent attributes read and written by tree nodes (`nav/src/behavior.rs`, `behavior_tests.rs`) | No typed blackboard or shared (squad) blackboard; EA05-10 Lua leaf and blackboard open (R27) |
| Shared and individual memory, target tracking | P | S, T: perception keeps each sensed character separately | No memory of last-seen position or forgetting |
| Behavior tree improvements, reuse | P | S, T: tree assets shared by many agents | No Lua leaf, subtrees, parallel, or services; ticked every frame |
| Configurable decision intervals | M | — | |
| Perception events | V | S, T: `PlayerSensed`/`PlayerLost(sense, player)`, `nav/src/perception_tests.rs` | Senses players only, not other NPCs or noises |
| Scriptable AI actions | P | S: scripts set Destination and Velocity | Needs the Lua leaf |
| Utility AI, GOAP, threat assessment, personalities | M | — | |
| Interruptible and priority selection | V | S, T: Selector re-checks from child 1 each frame | |
| Squads, leaders, shared targets, formations, cover | M | — | |
| Crowd avoidance | M | S: agents walk through characters and each other | EA05-11 (R27) |
| Dynamic navigation updates | V | S, T: worker rebuilds, detours, `Blocked` status | |
| Nav links, multiple agent sizes, area costs, restricted areas | M | — | EA05-08 nav profiles (R27); jump and climb links coordinate with AP2 |
| Hierarchical and large-world navigation | M | S: one mesh for the loaded world | *verify* behaviour with streaming on |
| Environmental queries | M | — | |
| Patrol routes | V | S, T: `PatrolSpline` (Phase 73) | |
| Schedules, routines, location preferences, persistent NPC state, reduced distant simulation | M | — | World state saves keep NPC Instances, not their AI state |
| AI on the dedicated server | V | S, T: R23.1 (#643), `server/src/npc_tests.rs` | |
| Debug: nav mesh and agent path overlays, failure warnings | V | S, T: `app/nav_overlay.rs`, `viewport/overlays.rs` | |
| Debug: live tree execution, blackboard, perception ranges, decision scores, AI CPU time | M | — | |

## AE-03 Localization and internationalization

What exists ([ui.md](../../ui.md), String table): `strings.json` with languages and keys, `TextKey` on Label and Button, `LocalizationService` (`Language`, `Languages`, `GetString`), a "set language" block, the UI Designer's Strings tab, and the `strings` sample. Text is drawn with glyphon (cosmic-text), which shapes text and handles bidirectional runs and font fallback, but nothing in the repo tests Arabic, Hebrew or CJK text.

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Translation keys, tables, default language, runtime switching | V | S, T: `core/src/strings.rs`, `project/src/strings.rs`, `crates/samples/projects/strings` | |
| Fallback chains | P | S | Falls back to the element's source `Text` only, not to another language |
| Missing translation detection, validation | P | S: Strings tab shows empty cells (*verify*) | No report or Asset Check rule |
| Parameter substitution, pluralization, locale-aware numbers, dates, currency | M | — | |
| Lua and blocks | V | S, T: `LocalizationService`, Looks block | |
| UI Designer | P | S, T: `TextKey` on Label and Button only | Not TextInput placeholder, RichText, Dropdown options (*verify*) |
| Dialogue, quests, notifications, menus, subtitles, error messages | M | — | Dialogue and quest text is not keyed (*verify*) |
| Unicode font fallback, shaping, bidi | P | S: glyphon dependency | Unverified for RTL and CJK; no bundled non-Latin font |
| Right-to-left layout mirroring | M | — | |
| Authoring: CSV/JSON import and export, extraction, statistics, duplicates, pseudo-localization, layout expansion preview | M | — | |
| Localized media (voice, images, cinematics) with fallback | M | — | |
| Editor localization | D | EA09-16 (R28, "later") | Not part of AE-03 unless Paul adds it |

## AE-04 Advanced audio production

What exists ([scripting/api-sound.md](../../scripting/api-sound.md)): kira 0.12, SoundService with SoundGroups as sub-tracks, per-Sound and per-group effects (reverb, EQ and others), level meters, ReverbZones, occlusion and roll-off (G8), the default audio settings UI, volume sliders, saved group volumes, and the `mixer` sample.

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Buses, effects, metering, reverb zones, occlusion, roll-off | V | S, T: `crates/audio/src/effects.rs`, `render_tests.rs`, `core/src/sound/tests.rs` | |
| Per-category volume controls | V | S, T: UserAdjustable groups, settings UI, saved volumes | |
| Audio event assets, random/sequential/weighted containers, pitch and volume randomization, playback conditions | M | — | |
| Priorities, voice limits, virtualization | M | — | EA05-13 voice limit (R26) |
| Streaming long sounds off the frame thread | M | — | EA04-18 (R26) |
| Adaptive music: states, layers, crossfades, beat sync, loop points | M | — | kira has clocks for beat sync |
| Footsteps | P | S: a footstep block template in `blocks-runtime/src/catalogue.rs`; animation markers | No surface-based selection |
| Ambience, indoor/outdoor transitions, audio zones, dynamic reverb, propagation | P | S: ReverbZone, occlusion rays | No zone-based mix change |
| Snapshots, ducking, loudness monitoring | M | — | |
| Waveform preview, trimming, loop editing | P | S: waveforms in the sequencer and lip-sync views | No non-destructive trim or loop points on a Sound |
| Audio Studio | X for now | — | Extend the mixer and Properties first, as the brief says |

## AE-05 Advanced camera framework

What exists ([scripting/client-server.md](../../scripting/client-server.md), Camera): `CameraType` Custom, Scriptable, Fixed, Follow and Track; `Camera` viewpoint Instances shown in the editor with frustums (#543); `Shake`; camera tweens; screen-point rays; first- and third-person controllers; camera collision (#650); look sensitivity and invert (#657); top-down and vehicle templates; the Sequencer and movie renderer with depth of field.

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Camera modes above, shake, tweens, collision, look settings | V | S, T: `script/src/camera.rs`, `camera_tests.rs` in script, player and editor | |
| Virtual cameras with priorities and blending, transition curves | M | — | Tweens give one-off moves only |
| Multiple target groups, constraints, damping tuning | P | S: Follow/Track damping | |
| Orthographic and isometric game cameras | M | — | Also a prerequisite for AE-15 |
| Side-scrolling, lock-on, spectator cameras | M | — | |
| Vehicle-following camera | P | S: vehicle template (*verify* what it uses) | |
| Rails, spline movement, camera zones, auto framing | P | S: Sequencer keyed cameras, splines in `core::spline` | No runtime rail component |
| Depth of field, sequencer integration | V | S, T: post DoF, `editor/src/sequencer.rs`, [editor/movie.md](../../editor/movie.md) | |
| Recoil | M | — | |
| Reduced-motion shake scaling, motion-sickness options | M | — | `ReducedMotion` covers UI motion only |
| Split-screen | M (assess only) | — | One local player per process today |

## AE-06 Automated optimization and production diagnostics

Most of this exists: the Performance Advisor (`crates/editor-advisor`, [editor/performance-advisor.md](../../editor/performance-advisor.md)), Asset Check, the Profiler with memory and system usage, `axcenity-bench-check`, the Graphics Benchmark, and crash logs with backtraces (#626).

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Missing LODs, polygon counts, shadow casters, draw calls, texture and mesh budgets, scripts that hitch, idle unanchored parts, streaming advice | V | S, T: `editor-advisor/src/rules.rs`, `tests.rs` | Fixes are previewed and undoable |
| Duplicate, unused (conservative) and missing assets, wrong-case references | V | S, T: `project::check_assets`, `unused_assets`, #661 | |
| Oversized textures, compression mistakes | P | S: texture budgets, cooking | No per-asset rule |
| Excessive collision geometry, expensive materials, scene complexity | M | — | |
| Platform validation profiles (low/mainstream/high desktop, mobile, VR, server) | M | S: AXP1-F small-GPU limits profile (tests only, #580) | |
| Runtime: scripts, draw calls, memory, frame times | V | S, T: Profiler, `core::memory`, Tracy | |
| Runtime: AI cost, replication overload, particle counts, slow loads | P | S: server stats, budgets | No advisor rules |
| Crash reports with backtraces | V | S, T: #626 (editor, server, player; device-lost logged) | |
| Symbolized traces for shipped builds | P | S | Release builds' symbols aren't kept (*verify*) |
| Diagnostic report export, opt-in submission | M | — | Submission needs AE-11's client and a privacy decision |
| Regression comparisons | P | S, T: `axcenity-bench-check` for the engine | Not for a developer's own project |

## AE-07 Advanced accessibility

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Text scaling, higher contrast, reduced motion (UI) | V | S, T: `core/src/ui_settings.rs`, `ui/src/accessibility.rs`, `accessibility_tests.rs`, `crates/samples/projects/accessibility` | |
| Persistence between sessions | V | S, T: saved as SaveService settings `UI/*` | Per slot; *verify* outside slots |
| Input remapping | V | S, T: `UserInputService:RebindAction`, saved as `Input/<name>`; game menu Controls page | |
| Adjustable sensitivity, invert | V | S, T: #657 | |
| Keyboard and controller UI navigation, focus ring | V | S, T: `ui/src/interact/focus.rs`, `ui/src/gamepad.rs`, `focus_tests.rs` | |
| Accessible names | P | S, T: `AccessibleName` | No bridge to an OS screen reader |
| Screen-reader semantics, platform text-to-speech | M | — | AccessKit is the usual Rust bridge (decision AE-D5) |
| Subtitles, closed captions, speaker identification, backgrounds, sound indicators | M | — | |
| Hold/toggle alternatives | M | — | |
| Colour vision deficiency simulation, accessible palettes | M | S: the editor's design-system palette only | |
| Configurable camera shake | M | — | With AE-05 |
| Safe restore of defaults | P | S: settings pages (*verify* a reset) | |
| UI Designer checks: contrast, target size, labels, navigation paths | P | S: focus arrows; settings preview (`editor-ui-designer/src/accessibility.rs`) | No checker |

## AE-08 Cross-platform expansion

Owned by the cross-platform thread's AXP plan ([cross-platform-expansion/](../cross-platform-expansion/README.md)); the AE program tracks it and does not duplicate it. AXP2 needs Paul's go.

| Item | Status | Evidence | AXP phase |
|---|---|---|---|
| Platform foundations: folders, player as a library, game from bytes, surface release and suspend/resume, off-axis projection, small-GPU limits, target compile gate | V (H pending) | S, T: #560–#563, #578, #580, ADR-0056 | AXP1 (hand checks and B0 Windows/Mac open) |
| Android packaging, touch, lifecycle, signing | D | outline | AXP2 |
| Mobile rendering, texture compression (ASTC), thermal | D | outline | AXP3 |
| OpenXR PC VR | D | outline | AXP4 |
| Standalone VR | D | outline | AXP5 |
| iOS and iPadOS | D | outline | AXP6 |
| Editor export to new targets, mobile dev tools (device presets, safe-area overlays, touch simulation) | D / M | outline | AXP7 (mobile tools are not yet in any outline: AE-08.4 adds them to AXP7) |
| Cross-platform multiplayer | D | outline | AXP8 |
| VR gameplay framework (grab, teleport, comfort) | M | — | Not in AXP: AE-08.6 adds it after AXP4 |

## AE-09 Procedural world and level creation

What exists ([research/procedural-worlds.md](../procedural-worlds.md), PW1–PW8 merged): terrain generators and erosion, scatter rules, biomes, world presets, terrain paths and roads, conform and blend, the BuildingGenerator, terrain holes with cliff and cave-mouth pieces, and a voxel spike.

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Seeded, deterministic, rule-based scatter; biomes; presets; non-destructive regeneration | V | S, T: `procedural/src/terrain_scatter.rs`, `terrain_scatter_tests.rs`, #655 noise table | |
| Localized regeneration, validation, debugging views | P | S | |
| Rooms, connection points, corridors, dungeon layouts, branches, encounter and loot placement | M | — | Levels (`project/src/levels.rs`) can hold the result |
| Navigation validation of generated layouts | M | S: nav mesh exists | |
| Modular buildings and floors | V | S, T: `procedural/src/building.rs`, `building_tests.rs` (PW6) | |
| Interiors, districts, street layouts | M | — | |
| Roads | V | S, T: `TerrainPath`, SplineMesh, Route (PW4) | |
| Caves, overhangs | P | S, T: PW7 holes and pieces; PW8 voxel spike | Full voxel build waits on its benchmark |
| Rivers, resources, points of interest, encounter locations | M | — | |
| Procedural node graph | D (later) | S: `editor-node-graph` canvas exists | Only when rules stop being enough |

## AE-10 Multiplayer production readiness

What exists ([architecture/networking.md](../../architecture/networking.md), MP0–MP6a, SH0–SH5, R21/R23, Shield 0–9): renet with postcard, server authority, replication, streaming, ownership, client prediction for characters, lag compensation, replays, secure connections with tokens, relay with join codes and hole punching, UPnP/PCP/NAT-PMP, Steam lobbies and transport, bots (`--churn`, `--flood`, `--cheat`), network emulation (#654), chunked join snapshots (#652), decoder fuzzing (#617), server JSON logs, `/health` and a console with kick, say and bans (#646–#649), and Shield's evidence, enforcement and admin safeguards.

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Dedicated and listen servers, replication, prediction, reconciliation, lag compensation, ownership, streaming, reconnect | V (one machine) | S, T: `net/src/*_tests.rs`, `server/src/npc_tests.rs` | **No game networking has run between two real computers** (G13, MP7 open) |
| Interest management | I | S, T: streaming (off by default) | Per-player visibility EA07-21 open |
| Bandwidth and congestion | I | S, T: motion budget 24,000 B/s per player, backlog split #652 | Not measured on a real link |
| High latency, packet loss | V (emulated) | S, T: `--emulate` (#654), `emulate_tests.rs` | |
| Malformed traffic | V | S, T: `decode_fuzz_tests.rs`, `shield_fuzz_tests.rs` | |
| Load-testing tool | V | S, T: `axcenity-bots` | Measured to 16 bots in the container (PI-1); practical capacity unknown |
| Session creation, LAN discovery, relay join codes, Steam lobbies, password sessions | V | S, T: `net/src/discovery.rs`, `relayed.rs`, `crates/steam`, #587 | |
| Public/private lobbies as one provider-neutral interface | P | S | Three mechanisms, no common `Sessions` interface |
| Readiness, parties, invitations, reserved slots, spectator sessions, server handoff | M | — | Steam invites only through Steam (*verify*) |
| Admin roles and permissions | P | S: `ConsoleService.AllowedUserIds` | One level |
| Kick, ban, audit trail, rate limiting, security monitoring | V | S, T: Shield Phases 4–6, 8; `server/src/console.rs` | Owner: Shield (do not duplicate) |
| Remote administrative interface | M | S: stdin console only | Must be authenticated (Shield's identity rules) |
| Structured configuration file | P | S: flags plus `shield.json` | No server config file |
| Headless deployment, graceful shutdown, health endpoint, structured logs | V | S, T: `server/src/health.rs`, #646, #648 | |
| Readiness and metrics endpoints | P | S: `/health` JSON | No readiness or Prometheus-style metrics |
| Backup hooks, save recovery | P | S, T: a damaged player file is kept and reported (#586) | No backup hook |
| Container image, deployment docs | D | R19 O2 | |
| Version compatibility | V | S, T: protocol version in the handshake, `releases/formats.toml` pins (#633) | |

## AE-11 Axcenity Online services

Designed, not built: [research/online-services.md](../online-services.md) (R19, O1–O9) and [collaborate-accounts.md](../collaborate-accounts.md) (C12). The Django website lives in another repository that this audit could not read; its capabilities are unverified.

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Versioned service API, one `online` client, scoped tokens, device identity, credential storage, offline fallback | D | R19 §5, principles P1–P5 | Device keys exist (Collaborate, `net::identity`) |
| Remote persistence (profiles, inventories, transactions, idempotency, migrations, export, deletion) | M | — | Local saves V; a persistence seam for several servers is EA07-15 (R23) |
| Matchmaking | M | S: Steam matchmaking lobbies only | |
| Cross-server messaging, presence, transfers | M | — | |
| Self-hosted deployment recipe | D | R19 O2 | |
| Managed hosting platform, billing | D | R19 O8, O9 | Business decision; paid infrastructure needs Paul |
| Privacy and security model | D | R19 §6 | |

## AE-12 Game publishing and distribution

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Build profiles, development and release builds, build reports | V | S, T: R13 (#268), `project/src/build_profiles.rs`, [project/export.md](../../project/export.md) | |
| Cooked-only packages, zstd compression, installers per OS, game icon | V | S, T: G12 (#243), `editpe` | Hand checks per OS listed in the export doc |
| Dedicated server build target | P | S | EA07-13 (R23) open |
| Command-line builds | P | S (*verify* a headless Build Game entry) | |
| Dependency validation, reproducible builds | P | S: Asset Check before build | |
| Signed game builds | V | S, T: Shield Phase 7 (developer key, `--require-signed-by`) | Signing exists; manifests don't |
| Game version manifests, channels, notes, history, rollback | D | R19 O1 | Engine release machinery (`crates/release`, `updater`) is the pattern |
| Incremental updates, resumable verified downloads, atomic install, recovery, DLC manifests | D | R19 O1; the engine updater does this for the engine | |
| Steam | P | S, T: `steam` in `axcenity.json`, `crates/steam` | Upload helper EA09-07 (R28) open; Valve's real library not yet run (EA07-11) |
| itch.io, developer-hosted downloads | M | — | EA09-07 |
| Mobile store distribution | D | AXP2, AXP6 | |

## AE-13 Runtime modding and user-generated content

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Editor plugins with trust prompt | V | S, T: `crates/plugins`, `plugins/src/trust.rs` (#601) | Kept separate, as the brief asks |
| Mod manifests, IDs, versions, dependencies, conflicts, load order, install, enable | M | — | |
| Sandboxed Luau for untrusted code, memory cap | V (reusable) | S, T: allowlist sandbox, per-context memory cap (#597), watchdog | Needs per-mod capability limits |
| Archive extraction limits | V (reusable) | S, T: #595 | |
| Package signatures | V (reusable) | S, T: Shield Phase 7 signatures, Phase 10 signed bundles (#698 open) | |
| Multiplayer content agreement | P | S, T: Shield's content hash in `Hello` (Phase 7) | Covers the base game, not a mod list |
| Distribution (Toolbox, Workshop) | M | S: Toolbox providers | |

## AE-14 Advanced rendering and scalability

Most of this area belongs to active or finished threads: performance initiative (PI), runtime lighting and RT, realism pass, native RT/GI evaluation, VRAM pass.

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Light probes (baked, real-time tiers), reflection probes, probe placement and validation | V | S, T: R18.1–R18.4, [rendering/lights.md](../../rendering/lights.md), [rendering/reflections.md](../../rendering/reflections.md) | |
| Baked lightmaps, automatic lightmap UVs, bake preview | M | S: a second UV set is read, not used | Valuable for AXP3 mobile and AXP5 standalone VR |
| Dynamic resolution, quality presets, Automatic | V | S, T: `render-types/src/dynamic_resolution.rs` (PI-4), [rendering/settings.md](../../rendering/settings.md) | |
| Adaptive shadow, particle and reflection quality from frame time | P | S: dynamic resolution only | |
| Thermal-aware mobile quality, VR frame-time management | M | — | AXP3, AXP4 |
| GPU-driven drawing, virtual geometry | X for now | [native-rt-virtual-geometry-gi.md](../native-rt-virtual-geometry-gi.md) (evaluated 2026-12-01) | Revisit on a measured need |
| Texture residency and budgets | V | S, T: ADR-0051, VRAM pass #491–#493 | |
| GPU culling, occlusion | P / deferred | S: CPU culling; occlusion measured ≤ 1.9 ms | |
| Shader variants, background and cached compilation | P | S, T: disk pipeline cache (#664); first-sight stalls EA02-11 (PI-7) | |
| Portals, planar reflections, mirrors | M | S: SSR and RT reflections exist | |
| Advanced transparency | P | S (*verify* sorting and OIT) | |
| Variable rate shading | B | wgpu 30 has no VRS | |

## AE-15 2D and 2.5D

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Orthographic game camera | M | — | AE-05 |
| Sprites, sprite animation, layers, parallax, pixel-perfect | M | S: particle sprites and flipbooks (R17.2c) and BillboardGui only | |
| Billboards | V | S, T: BillboardGui | |
| Axis-constrained movement | P | S (*verify* rapier axis locks exposed) | |
| Tilemaps, palettes, tile rules, chunking | M | — | |
| Dedicated 2D physics, 2D lighting, 2D navigation | X unless measured | — | rapier3d with locked axes first; coordinate with the physics program |

## AE-16 Web platform research

| Item | Status | Evidence | Notes |
|---|---|---|---|
| WebGPU rendering | P | S, T: wgpu; AXP1-F tests the WebGPU-default limits profile (#580) | |
| Luau on WebAssembly | B | S: Luau codegen is off on targets without it; `luau0-src` is C++ needing a wasm C++ toolchain | The first thing a feasibility report must settle |
| Audio, filesystem, IndexedDB, networking (WebSocket/WebTransport), startup, memory | M | — | renet uses UDP; the browser needs another transport |
| Feasibility report and minimal demo | M | — | Policy: research only until the desktop is reliable |

## AE-17 Developer ecosystem and onboarding

| Feature | Status | Evidence | Notes |
|---|---|---|---|
| Learn learning path, Documentation page, generated API reference | V | S, T: #151, #158, #187, [editor/learn-and-docs.md](../../editor/learn-and-docs.md) | Learn's samples are missing in installed editors (EA09-01, R28) |
| HTML guides | V | guides thread (#567, #614, #678) | |
| Templates (5 genres plus Ground and Empty), user templates | V | S, T: `crates/testing/tests/templates.rs` | |
| Start screens, Ctrl+K search, contextual help | V | S, T: #138, #552, #76 | |
| First-launch onboarding, interactive tutorials, guided troubleshooting | P | S | One beginner track is EA09-05 (R28) |
| Plugin, importer and inspector APIs | V | S, T: G10, P7 plugin API 3 (#383) | Versioning guarantees *verify* |
| MCP tool coverage | V | S, T: `crates/mcp`, [editor/mcp.md](../../editor/mcp.md) | |
| Contributor workflow, community files | V | #638 | |

## AE-18 Reference games

| Reference game | Today | Missing systems |
|---|---|---|
| 1 Multiplayer survival | M | Items, crafting, construction, resources, persistence (AE-01, AE-09, AE-10, AE-11) |
| 2 Arena shooter | P: Arena template (teams, melee, kills) and First Person template (blaster, targets) | Projectiles and weapons, rounds, matchmaking, spectator (AE-01.4, AE-01.6, AE-05, AE-11.3) |
| 3 Adventure RPG | P: dialogue, quests, data tables samples | Items, progression, factions, schedules, localization (AE-01, AE-02.5, AE-03) |
| 4 Racing | P: Vehicle template (race, seat) | Vehicle physics (AP5), cameras (AE-05), leaderboards (AE-01.6) |
| 5 Mobile platformer | M | Android (AXP2), touch controls, 2.5D camera (AE-05, AE-15) |
| 6 VR exploration | M | OpenXR (AXP4), VR interaction (AE-08.6) |
