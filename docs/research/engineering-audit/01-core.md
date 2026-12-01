# 01 — Core architecture and engine foundations

Agent 01. Scope: `core`, `scene`, `sim`, `project`, `save`, `render-types`, `workspace-hack`, and how other crates use them: the Instance tree, the class system, properties, signals, serialization, ownership and memory, threading, crate boundaries. Repo at 6044416 (read only). No builds were run. Only `cargo metadata --no-deps` and `cargo tree -i` were used.

## Summary

The foundation is sound and better kept than most engines this young. The generational-arena Instance tree (ADR-0002) is simple, and every lookup returns `Option`/`Result`. A deep copy is just `World::clone`. Network IDs are the arena IDs (`crates/core/src/arena.rs:47-62`). The class and tag index, revision log and structure versions (M2, PI-17) replace tree walks where it was measured to matter. `sim::Schedule` (M1) is a small, data-driven step table: four hosts run it, one `DRIFT` line is left (`crates/sim/src/steps.rs:89-93`), and a test checks the frame-loop doc against it. Error handling in runtime paths is disciplined: no `.unwrap()` outside tests in `core`, `scene`, `save`, `physics`, `anim`, `gameplay`, `character`, `nav`, `assets` or `server`, and the remaining `expect`s state invariants. Platform-specific code stays out of the shared crates (0 `cfg(target_os)` in `core`, `scene`, `project`, `save`, `sim`). The server's `class_defaults` hash check in the handshake already guards against default drift between peers (`crates/net/src/handshake.rs:253-274`, `:333`).

**Top three problems:**

1. **World files save Instance references as name paths.** With same-named siblings, a weld, joint or ObjectValue silently points at the first sibling after save and reload (EA01-1). This is data corruption, and the fix is small.
2. **Every `World` mutator updates up to seven change-tracking mechanisms by hand.** `World::set_prefab` updates none of them, so Collaborate never syncs prefab links (EA01-2). In the same layer, the editor's undo keeps whole-World copies with no limit (EA01-4).
3. **Class and property metadata (types, docs, enums, read-only rules, editor sections) is spread over at least five files in four crates** (EA01-7). Some layering rules are only half true: `render` links `core` through `perf-report` (EA01-5), and 12 rows of `crates.md` disagree with the manifests (EA01-6). The naming thread's class aliases need one choke point in `core`, because class names are persisted in places the project upgrade never rewrites (EA01-8).

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| Generational arena | 1 (3 at the network edge) | `crates/core/src/arena.rs` | Clean; replica and ID-block modes. `insert_at` trusts any index (EA01-3) |
| Instance tree, `World` API | 1 | `crates/core/src/world.rs` | All access goes through `World`; Option/Result everywhere; deep clone keeps IDs |
| Class system (`ClassName`, 4,096 lines) | 3 | `crates/core/src/class.rs` | One ~2,400-line `own_properties` match; superclasses as strings; metadata elsewhere (EA01-7) |
| Property storage | 2 | `world.rs:56-74` | `BTreeMap<&'static str, Value>`, 30 entries per Part today; L1 measured "not now" (`docs/benchmarks.md:651-671`) |
| Value types and enums | 3 | `crates/core/src/value.rs:191-220` | Two enum representations: 5 typed variants plus `EnumItem{String,String}`, with no registry in `core` (EA01-7) |
| Change tracking (ChangeLog, EditJournal, RevisionLog, structure/service/child-order versions, Workspace moves, `destroyed`) | 3 | `world.rs:315-382`, `journal.rs`, `revisions.rs` | Seven mechanisms, each kept up by hand in every mutator (EA01-2) |
| Class and tag index (M2) | 1 | `crates/core/src/index.rs` | `check_index` runs in every game test |
| Events and signals | 1 | `world.rs:255-300`, ADR-0005 | Deferred `Change` records; scripts fire them at fixed points |
| Prefab links | 2 | `crates/core/src/prefab.rs`, `world.rs:1705-1713` | Not journaled and not a revision change (EA01-2) |
| World-file serialization | 3 | `crates/project/src/world_file.rs` | Deterministic, migrated (ADR-0016); references by name path (EA01-1) |
| Save format | 1 | `crates/save/src/state.rs`, `migrate.rs` | Versioned, with fixtures; matches by name and place among same-named siblings |
| Network wire | 1 | `crates/net/src/wire.rs`, `handshake.rs:253` | Postcard; class-defaults hash in the handshake |
| Format versioning (`releases/formats.toml`) | 2 | `releases/formats.toml` | 5 of about 25 persisted formats are tracked (EA01-9) |
| Frame schedule (M1) | 1 | `crates/sim/src/schedule.rs`, `steps.rs`, `host.rs` | `fn` pointers in one table; `HostIo` defaults fit headless hosts; golden-order tests |
| Threading model | 1 | `wiki/Architecture/Threading-Model.md` | World on one thread; workers get copies or `Arc`s. Several pools with no global cap are already PI matrix Phase 9 (status 3) |
| Ownership, memory, `World::clone` | 2 | `world.rs:309-382`, `memory.rs` | 3.3 KB a Part; clone of 10k Parts takes 11.5 ms (`docs/benchmarks.md:668-670`). Undo copies have no limit (EA01-4) |
| Runtime state beside Instances ("components") | 1 | `world.rs:338-349` | Animator, face and track state live in `World` side tables; physics, particles and nav keep their own maps by `InstanceId`. Both work; the split is by who reads them |
| `render-types` (M8) | 1 | `crates/render-types/src/` | The server links no wgpu. The draw list still lives in `render` (EA01-13) |
| Crate graph and boundaries | 3 | `Cargo.toml`s; `docs/architecture/crates.md` | No cycles. `render → perf-report → core` (EA01-5); `collab → net` (EA01-12); docs drift (EA01-6) |
| `workspace-hack` (hakari) | 1 | `.config/hakari.toml` | Keeps winit and wgpu out of the server on purpose. Side effect: `core` builds 130 packages |
| Error handling | 2 | — | thiserror in `core`, `save`, `project`, `assets`; about 200 `Result<_, String>` in libraries; `anyhow` in `render`'s library API |
| Platform isolation | 1 | `crates/platform` | Folders go through one crate; `steam` is loaded at run time (ADR-0054) |
| `ScriptRuntime` surface | 2 | `crates/script/src/lib.rs:255-320` | 132 public methods, 38 `take_*` drains (L7 is partly done) (EA01-15) |
| Editor crate | 2 | `crates/editor` | 218k non-test lines; `EditorApp` has 188 fields (EA01-14) |

## Findings

### EA01-1 — World-file Instance references silently retarget through same-named siblings
- **Status:** 3 · **Priority:** P1 · **Size:** M · **Extends:** NEW (world format; ADR-0016)
- **Evidence:** `reference_json` writes only names (`crates/project/src/world_file.rs:283-298`). `resolve` follows `find_first_child` (`:259-280`, `:269`). The doc admits it: "a path through siblings with the same name finds the first" (`world_file.rs:57`, `docs/project/world.md:68`). Weld `Part0`/`Part1` and joint `Attachment0`/`Attachment1` are `Value::Instance` (`crates/core/src/class.rs:3274-3275`, `:3765`). The same file already writes `[name, nth]` segments for prefab removals (`segment_json`, `:1116-1121`). Saves already match by place among same-named siblings (`docs/architecture/saves.md:32`), so the world file is the odd one out. The editor names many new objects uniquely (`editor-tools/src/tree.rs:1248`), but a user's rename, imports and plugin edits are not constrained, and Roblox-style content is full of siblings named "Part".
- **Impact:** A Model with several children named "Part" and welds between them reloads with every weld pointing at the first "Part". The welded assembly changes shape or collapses, with no error.
- **Recommendation:**
  - Write a path segment as `[name, nth]` when earlier siblings share the name, reusing `segment_json`.
  - Have `resolve` take the nth same-named child.
  - Raise `world` to 3 in `formats.toml` and add a migration (old files still read as today).
  - Optionally, warn in Asset Check when a saved reference passes through ambiguous names.
- **Acceptance:**
  - A round-trip test: a Model with three children named "Part" and two WeldConstraints targeting the 2nd and 3rd keeps both targets through `write_world`/`parse_world`, and through prefab and level files.
  - Every sample project and template loads with identical references.
- **Compares:** Roblox `.rbxl` and `.rbxlx` store referent IDs. Unity stores fileIDs. Godot's NodePaths are unambiguous because sibling names are unique there.

### EA01-2 — Seven change-tracking mechanisms kept by hand; `set_prefab` updates none, so Collaborate never syncs prefab links
- **Status:** 3 · **Priority:** P1 · **Size:** M · **Extends:** Collaborate (ADR-0020, TC2) / NEW
- **Evidence:**
  - `World` keeps `changes` (scripts), `journal` (undo, Collaborate, plugins), `destroyed`, `revisions` (PI-17), `structure_version`/`service_versions`/`child_order_version`, `workspace_moves`, and per-Instance `revision`/`motion_revision` (`crates/core/src/world.rs:315-382`).
  - Every mutator updates them one by one: `set_name` at `:1525-1541`, `reparent` at `:1262-1349`, `set_known_property` at `:1570-1655`, `add_tag` at `:1716-1739`.
  - `set_prefab` updates none of them, not even the journal (`world.rs:1705-1713`). It is called when a prefab is placed, applied and unpacked (`crates/editor/src/app/assets.rs:541`, `app/prefabs.rs:44`, `:216`).
  - `collab` has no mention of prefabs (`grep -i prefab crates/collab/src` is empty). The editor sends "whatever changed the edit World each frame from its edit journal" (`crates/editor/CLAUDE.md`).
- **Impact:**
  - In a Collaborate session, a prefab copy placed by one member reaches the others and the host as plain Instances.
  - When the host or `collab-server` saves, the copy loses its prefab link, so later prefab edits stop reaching it. This is silent loss of structure.
  - Not reproduced end to end; the code shows no path that would carry the link.
  - More generally, any new mutator can forget one of the seven mechanisms. Only the index has a consistency check (`check_index`).
- **Recommendation:**
  - Add `Edit::Prefab { id, before }` to the journal, and a matching collab op that carries the prefab path, index and overrides.
  - Bump the instance revision in `set_prefab`.
  - Route all per-Instance bookkeeping through one private `World::touched(id, what)` function, so each mutator makes one call.
- **Acceptance:**
  - A collab convergence test (`crates/collab/src/convergence_tests.rs` style): member A places and applies a prefab copy; the host's saved `world.json` has `"prefab"` on it, and member B's `Instance::prefab()` is `Some`.
  - A test that replays a randomized mutation sequence and checks the journal, revision log and change log agree on which Instances changed.

### EA01-3 — `Arena::insert_at` allocates up to the index a peer sends
- **Status:** 3 · **Priority:** P1 · **Size:** S · **Extends:** NEW (network hardening; route to the networking/security specialist; MP3 limits follow-up)
- **Evidence:**
  - `insert_at` calls `self.slots.resize_with(index + 1, …)` for any index below 2³¹ (`crates/core/src/arena.rs:186-205`, `:193`), and `self.free.retain` is O(free list) (`:204`).
  - A joining client creates whatever IDs the host sends (`crates/net/src/replicate.rs:821-826`).
  - Collaborate clients trust the host (`crates/collab/src/apply.rs:186`, `wire.rs:629-631`).
- **Impact:** A malicious or buggy host can send one `Create` with index near 2³¹. The client then tries to allocate hundreds of GB and aborts. That crashes anyone who joins an untrusted game or session.
- **Recommendation:** Refuse indexes more than a fixed gap past `slots.len()` (for example 2²⁰), or past a per-world instance cap, and return `false`. Count it as a protocol violation in `net`'s limits.
- **Acceptance:**
  - Unit test: `insert_at` with index `2³¹ − 1` returns `false`, and the arena's capacity stays under 1 MiB.
  - A wire fuzz case (`wire_fuzz_tests.rs`, net equivalent) with a huge ID leaves the client running and logs a refusal.

### EA01-4 — Undo history has no limit and keeps whole-World copies
- **Status:** 3 · **Priority:** P1 · **Size:** M · **Extends:** NEW (editor; benefits from L1)
- **Evidence:**
  - `History.undo: Vec<Step>` has no cap (`crates/editor/src/history.rs:357`, `push` at `:939-946`; no limit constant anywhere in `history.rs`).
  - `StepKind::World` holds `WorldCopy(Box<World>)` (`:296-303`, `:327`).
  - 33 editor sites take `let before = self.world.clone()` for a whole-world step: Union (`app/solid.rs:245`, `:336`, `:376`), layers, prefabs, environment, spline content and others.
  - A Part costs about 3.3 KB of heap, and cloning 10k Parts takes 11.5 ms (`docs/benchmarks.md:668-670`).
- **Impact:** On a 10k-part place, each such step holds about 33 MB or more. A long session of unions and prefab Applies grows memory without bound (100 steps is about 3 GB).
- **Recommendation:**
  - Give history a memory budget (default 512 MB, set in Settings), measured with the existing `World::memory()`. Drop the oldest whole-world steps first.
  - Better: after the operation, turn before/after into a diff step with the comparison the plugin path already uses (`crates/editor/src/history/edits.rs:1-9`), and drop the copy.
- **Acceptance:**
  - A test does 200 whole-world steps on a 10k-part world and keeps history at or below the budget, with the newest N undoable.
  - The Profiler's Memory tab shows history bytes.
- **Compares:** Unreal's transaction buffer has a size limit in MB ("Undo Buffer Size" in Editor Preferences). Unity limits its undo stack too.

### EA01-5 — `render` links `core` through `perf-report`, breaking ADR-0003's "no engine crates"
- **Status:** 3 · **Priority:** P2 · **Size:** S · **Extends:** M8 / ADR-0003
- **Evidence:**
  - `cargo tree -p axcenity-render -e normal -i axcenity-core` prints `core ← perf-report ← render`.
  - `render` depends on `perf-report` for `Gpu` (`crates/render/src/hardware.rs:6`, `renderer.rs:177`).
  - `perf-report` uses only `axcenity_core::bench` (`crates/perf-report/src/lib.rs:24`, `bench.rs:9`).
  - `core::bench` is 1,248 lines of std-only timing with no `World` (`crates/core/src/bench.rs:1-12`).
  - The manifest comment claims "No engine crates here, on purpose" (`crates/render/Cargo.toml:9`).
- **Impact:** Every edit to `core` (`class.rs` changes almost every phase) rebuilds the renderer. The written invariant is false.
- **Recommendation:** Move `core::bench` into `perf-report` (or a std-only `bench` crate below it). Users (`sim/src/schedule.rs:3`, `server`, `testing`, `player`, `editor`, `ui/src/console.rs`) import it from there.
- **Acceptance:**
  - `cargo tree -p axcenity-render -e normal -i axcenity-core` prints nothing.
  - After touching `crates/core/src/class.rs`, `cargo build -p axcenity-render -v` reports `axcenity-render` as Fresh.

### EA01-6 — Forbidden crate edges are documented but only one is checked; `crates.md` disagrees with 12 manifests
- **Status:** 2 · **Priority:** P2 · **Size:** S · **Extends:** ADR-0001 / `scripts/check-platform.sh`
- **Evidence:**
  - `check-platform.sh` checks only player → editor code (`scripts/check-platform.sh:33-36`).
  - The wiki's forbidden-edge table says "Crate manifest" for `render → core` (`wiki/Architecture/System-Dependencies.md:76`), which a manifest can't catch transitively.
  - Comparing `cargo metadata` with `docs/architecture/crates.md` gives:
    - `render` +perf-report, +platform (l.20)
    - `save` +platform (l.29)
    - `script` +terrain, −nav (l.30)
    - `testing` +perf-report (l.33)
    - `net` +assets, character, physics, relay, steam (l.34)
    - `server` +character, perf-report, sim, −physics (l.36)
    - `collab` +net (l.39)
    - `player` +perf-report, platform, steam (l.46)
    - `editor-benchmark` +perf-report (l.50)
    - `editor-model-studio` +physics (l.52)
    - `editor` +avatar, collab, convert, perf-report, repo, samples, steam, usage (l.55)
    - no rows for `platform`, `steam`, `samples`
- **Recommendation:** Add a `scripts/check-crates.py` that uses `cargo metadata` (no build) to:
  - check the forbidden-edge table transitively, and
  - diff `crates.md`'s "May depend on" column against the manifests.

  Model it on `the_frame_loop_doc_lists_the_schedule`, and add it as a `check-platform` step.
- **Acceptance:** On today's tree the script fails with exactly the drift above and `render → core`. After the doc fix and EA01-5 it passes, in under 5 s with no compilation.

### EA01-7 — Class and property metadata is spread over at least five places
- **Status:** 3 · **Priority:** P2 · **Size:** L · **Extends:** L1 (as its step 0: schema without the storage change) / naming thread
- **Evidence:**
  - Names, types and defaults are in `crates/core/src/class.rs:1124-3500`.
  - Property and event docs are in `crates/script/src/definitions/docs.rs` (6,629 lines, keyed by `(ClassName, &str)`).
  - Editor sections come from name heuristics such as `ends_with("Map")` (`crates/editor/src/properties/groups.rs:440-470`).
  - Enum item lists exist twice: `crates/editor/src/properties/values.rs:461-500` and `crates/script/src/types.rs:678`, `:748`. `core` has no enum registry, so `set_property` checks only `ValueKind::EnumItem`, and world files accept any `"Enum.Item"` text (`world_file.rs:714-721`).
  - Read-only rules are ad hoc in `script/src/instance.rs:417` and `GameSystem::read_only` (`script/src/system.rs:66`).
  - Setter semantics are hard-coded in `World::set_known_property`: IntValue rounding, ClockTime wrap, Material presets (`world.rs:1579-1588`).
  - Write rules for world files are name lists (`world_file.rs:94-100`).
  - 777 string-literal property reads and 629 writes outside tests return `None` or `Unknown` on a typo, with no compile-time check.
- **Impact:** A new property means editing 3–5 files in 3–4 crates, and drift goes unnoticed. The naming thread's renames multiply this.
- **Recommendation:**
  - Add one static `PropertyInfo { name, kind, default, enum_name, flags }` table per class in `core`. Flags: script read-only, editor-only, written only when changed, motion, replicated, editor section.
  - Add an `ENUMS` registry in `core`.
  - `script`, `editor`, `project` and `net` read the table.
  - Keep `BTreeMap` storage (L1 stays "not now").
  - Add a debug assertion that every property name passed to `Instance::property` is known to some class.
- **Acceptance:**
  - Each enum's item list appears once in the repo (for example, `"PreciseConvexDecomposition"` in one table).
  - A test fails when a class property has no doc or editor section.
  - A world file with `CollisionFidelity.Banana` loads with a reported problem instead of silently.
  - Adding a property is a one-file change plus its doc string.
- **Compares:** Unreal `UPROPERTY` specifiers, Godot `PropertyInfo` usage flags and the Roblox API dump all keep this in one reflected table.

### EA01-8 — Class-name aliases need one choke point in `core`: class names are persisted where the project upgrade can't reach
- **Status:** 5 · **Priority:** P1 (active thread) · **Size:** M · **Extends:** Naming thread (ADR-0055, `docs/research/naming.md` PR 3)
- **Evidence:**
  - `ClassName::from_name` is a linear scan with one hard-coded alias, `"Button"` (`crates/core/src/class.rs:823-831`). Superclasses are string literals (`:836-868`).
  - Class names are stored as strings in:
    - game save slots in the player's data folder (`crates/save/src/state.rs:71`)
    - the network and Collaborate wires (`net/src/replicate.rs:822`, `collab/src/wire.rs:630`)
    - replays (`net/src/replay.rs`)
    - Version History snapshots (`project/src/versions/changes.rs`)
    - prefab and level files
  - The naming plan upgrades only world files and scripts (`docs/research/naming.md:53`).
  - `from_name` has 10 non-test call sites across 9 crates.
- **Impact:** Unless aliases live in `from_name` and `is_a`, old game saves, replays, Collaborate journals and restored versions stop loading their renamed classes after the rename. Players lose progress in shipped games.
- **Recommendation:**
  - Add `CLASS_ALIASES: &[(&str, ClassName)]` (and `SUPERCLASS_ALIASES`) in `core`, used by `from_name` and `is_a`.
  - `as_str` returns the new name.
  - Do the same for property-name aliases in the one schema table (EA01-7).
  - The `class_defaults` hash changes with the names, so protocols bump themselves.
- **Acceptance:**
  - Fixture tests load an old-name save slot, a `.replay`, a version-history snapshot and a prefab after the rename, and get the new `ClassName`s.
  - `Instance.new("ScreenGui")`, `IsA("ScreenGui")` and `GetService("ReplicatedStorage")` work and warn once as deprecated.

### EA01-9 — `formats.toml` tracks 5 of about 25 persisted formats
- **Status:** 2 · **Priority:** P2 · **Size:** S · **Extends:** NEW (release tooling; Build Game thread)
- **Evidence:**
  - `releases/formats.toml` lists project, world, axgame, save and network_protocol, each pinned by a test (for example `crates/net/src/tests.rs:466`).
  - Not tracked:
    - the Collaborate `PROTOCOL` (`crates/collab/src/handshake.rs:20`)
    - `REPLAY_VERSION` (`crates/net/src/replay.rs:29`)
    - the character description `DESCRIPTION_VERSION` (`crates/avatar/src/description.rs:16`, stored in projects)
    - build profiles (`project/src/build_profiles.rs:44`)
    - asset IDs, rig definitions, face profiles, lip sync and import presets (`crates/assets/src/*.rs`, each `FORMAT_VERSION = 1`)
    - the Depot DB schema (`toolbox/src/db.rs:22`)
  - Saves keep only non-default properties (`docs/architecture/saves.md:32`) but record no class-defaults hash, unlike the network handshake.
- **Impact:** A release can change a persisted format without `release check` asking for a `breaking` entry. Old saves silently take new class defaults.
- **Recommendation:** Add each persisted format to `formats.toml` with a pin test. Store `class_defaults()` (moved out of `net`, EA01-12) in save slots and replays, and log a note when it differs on load.
- **Acceptance:** `formats.toml` has at least 15 entries, each with a pin test. Changing `REPLAY_VERSION` without updating `formats.toml` fails a test.

### EA01-10 — Bulk destroy is O(N²) in a flat parent
- **Status:** 3 · **Priority:** P2 · **Size:** S · **Extends:** PI-13 (scaling limits)
- **Evidence:**
  - Each `destroy` detaches through `reparent`, which does `children.retain` over all siblings (`crates/core/src/world.rs:1298`). It then walks the subtree up to three times (`:1499`, `:1505`, `:1508`).
  - `ClearAllChildren` destroys children one by one (`crates/script/src/tree.rs:217-229`).
- **Impact:** By inspection (not measured), clearing a folder of 100k parts is about 5×10⁹ comparisons, so seconds. Clearing 10k projectiles or coins costs tens of ms. This is a hitch in games that clear pools.
- **Recommendation:** Add `World::destroy_children(parent)`: one pass that detaches all children, one walk per subtree, and the same events. Use it in `ClearAllChildren` and level unloads. Collect descendants once in `destroy`.
- **Acceptance:** A benchmark of `ClearAllChildren` at 10k and 100k flat parts shows linear time (under 50 ms at 100k in the container), with the same `ChildRemoved`/`Destroying` events in the same order (existing tests).

### EA01-11 — Re-setting a Material resets custom Metalness and Roughness
- **Status:** 3 (bug) · **Priority:** P2 · **Size:** S · **Extends:** NEW (QA follow-up)
- **Evidence:** `let material = value.as_material();` is computed whether or not the value changed. If it is a Material, Metalness and Roughness are overwritten with the preset (`crates/core/src/world.rs:1619-1646`). There is no test for setting the same material (`crates/core/src/world/tests.rs:367-387`). Scripts reach this through `script/src/instance.rs:488`.
- **Impact:** `part.Material = part.Material`, or a multi-select Material set on parts that already have it, silently undoes a creator's tuned surface. It also fires Change events for both properties.
- **Recommendation:** Apply the preset only when `*slot != value`.
- **Acceptance:** A test `setting_the_same_material_keeps_metalness_and_roughness` that also checks no `Change` is recorded.

### EA01-12 — `collab` pulls in the whole multiplayer stack for two items
- **Status:** 3 · **Priority:** P3 · **Size:** S · **Extends:** ADR-0020 / NEW
- **Evidence:** `collab` uses only `axcenity_net::WireValue` and `axcenity_net::class_defaults` (`crates/collab/src/wire.rs:20`, `handshake.rs:80`). Through `net` it links `script` (Luau), `physics` (rapier), `character`, `relay` and `steam` (cargo metadata). So does `collab-server`.
- **Recommendation:** Move `WireValue` and `class_defaults` into a small `wire` module crate below `net` (serde and postcard only); `net` re-exports them.
- **Acceptance:** `cargo tree -p axcenity-collab -e normal -i axcenity-script` and `-i rapier3d` print nothing. `net` and `collab` wire tests pass unchanged.

### EA01-13 — The draw-list contract lives in the GPU crate
- **Status:** 3 · **Priority:** P3 · **Size:** M · **Extends:** M8 / ADR-0003
- **Evidence:** `DrawList` and its item types are plain data (`crates/render/src/draw_list.rs`, 3,007 lines, no `wgpu`). `ui` takes only draw items and `RenderStats` from `render`. `scene` takes draw data and `glam` through `render` (`grep axcenity_render:: crates/ui/src crates/scene/src`). So `ui`, `scene`, `editor-kit` and every editor panel crate compile against wgpu and naga.
- **Recommendation:** Move `draw_list.rs` and the plain types it needs (Atmosphere, ToneMapping, `RenderStats`) into `render-types`; `render` re-exports them, so paths don't change.
- **Acceptance:** `cargo tree -p axcenity-ui -e normal -i wgpu` prints nothing. Editing a `.wgsl` file or `renderer.rs` no longer rebuilds `ui`.

### EA01-14 — Editor monolith still growing after G11 was marked done
- **Status:** 2 · **Priority:** P2 · **Size:** XL (incremental) · **Extends:** G11 / L6 (editor specialist owns this)
- **Evidence:** `crates/editor` is 289k lines, 218k of them non-test. `EditorApp` has 188 fields (`crates/editor/src/app.rs:224`). The gap analysis cites 177k lines and 118 fields (`docs/research/engine-gap-analysis.md:303`). G11 is marked "Implemented for every planned move" (`competitive-development-roadmap.md:71`).
- **Recommendation:** Reopen G11 with a numeric ceiling and measured incremental rebuild time.
- **Acceptance:** `EditorApp` field count and editor non-test lines recorded per release, with no growth over two releases. Incremental rebuild after a one-line panel edit measured before and after each move.

### EA01-15 — `ScriptRuntime` is the hub for every host side effect
- **Status:** 2 · **Priority:** P3 · **Size:** M · **Extends:** L7
- **Evidence:** 132 public methods across 8 `impl` files. 38 `take_*` drains (sound actions, particle emits, level loads, chat, kicks, replay requests…). The struct carries about 30 subsystems (`crates/script/src/lib.rs:255-320`). `HostIo`'s defaults exist mainly to drain them (`crates/sim/src/host.rs:63-84`).
- **Recommendation:** Collect host-bound requests into one `Outbox` enum drained once per frame by `sim`, and move further systems into `gameplay` behind `GameSystem` as L7 planned.
- **Acceptance:** `take_*` methods on `ScriptRuntime` go from 38 to at most 5. `HostIo` loses its drain-only defaults. No change in the golden schedule tests.

## Outdated docs

| Doc | Says | Code |
|---|---|---|
| `docs/architecture/crates.md:20,29,30,33,34,36,39,46,50,52,55` | Dependency lists per crate | Differ from manifests as listed in EA01-6; no rows for `platform`, `steam`, `samples` |
| `crates/render/Cargo.toml:9` | "No engine crates here, on purpose" | Depends on `perf-report` and `platform`, and so on `core` |
| `wiki/Architecture/Architecture-Overview.md:74` | "`render` depends only on `render-types`" | Also `perf-report` and `platform` (and transitively `core`) |
| `wiki/Architecture/System-Dependencies.md:25,30,42,50,53,54` | `render --> rt`, `save --> core`, `script --> … nav`, `net --> core & script`, server and player edges | Same drift as `crates.md`. `script` has no `nav` edge and has `terrain`. `net` also depends on assets, character, physics, relay, steam |
| `wiki/Architecture/System-Dependencies.md:76` | `render → core` forbidden, checked by "Crate manifest" | Present transitively; nothing checks it |
| `crates/save/CLAUDE.md:4` | "Depends on `core` only" | Also `platform` (`crates/save/src/lib.rs:607-610`) |
| `wiki/Architecture/Memory-Architecture.md:27` | "about 28 entries and ~2 KB of heap per Part (**Unverified**)" | Measured 3.3 KB and 26 entries (`docs/benchmarks.md:668-669`); the code now has 30 (`class.rs:2380-2430` plus collision 3, body 7, `Locked`) |
| `wiki/Architecture/Repository-Structure.md:20` | "The 28 workspace crates" | 53 crates in `crates/` |
| `docs/research/performance-initiative/matrix.md:11` | "A Rust workspace of 46 crates" | 53 |
| `docs/architecture/frame-loop.md:56` | "The editor runs steps 0-4 only during Play … its viewport lays out UI at step 5" | The schedule table (same file) and `Hosts::EDITOR_PLAY` run `levels.loaded`, `loading.screen`, `render_step`, the camera steps, `graphics.changed` and `streaming` (steps 5–6) in Play |
| `docs/research/engine-gap-analysis.md:303` | Editor "177k-line crate, 118-field `EditorApp`" | 289k lines (218k non-test); 188 fields |
| `crates/*/CLAUDE.md` (`render` 17.8 KB, `editor` 16.4 KB, `script` 9.3 KB, `core` 4.1 KB) | Root `CLAUDE.md`: "under 10 lines: what the crate is, which topic file to open, local constraints" | Under 10 lines only because each line is a paragraph; most of it is a module index that belongs in the topic files |
| `wiki/Architecture/System-Inventory.md` | Crate inventory | No rows for `convert`, `perf-report`, `usage` |

## Deliberately not recommended

- **An ECS, or moving per-Instance runtime state into components.** ADR-0002 holds up on the evidence. Clone-for-Play, network IDs, stale-safe lookups and the M2 index cover the "find all X" case. The split between `World` side tables (animators, faces) and system-owned maps (physics, particles, nav) follows who reads the state, and moving it would buy nothing measured.
- **Doing L1 (typed property slots) now.** Name lookups measured at about 9% of an S10k frame (`docs/benchmarks.md:651-671`). The schema table in EA01-7 is worth doing first because it fixes correctness and maintenance without touching storage, and it is the prerequisite L1 would need anyway.
- **Replacing `Result<_, String>` everywhere with typed errors.** About 200 sites, mostly at file and CLI boundaries where the message is the product. Not worth the churn. New public APIs that callers branch on should use thiserror enums, as `core` and `save` already do.
- **One shared JSON codec for world files and saves.** The two differ on purpose: world files take types from the class to stay short and diffable, while saves are self-describing so they survive class changes. Exhaustive `match` already makes a new `Value` variant a compile error in each codec.
- **Feature-gating `steam` out of `net`, `server` or `player`.** It is loaded at run time with no link-time dependency (ADR-0054, `crates/steam/Cargo.toml`), so a feature would add build combinations to test for no size or license gain.
- **Dropping hakari, or excluding more from it.** `core` resolving 130 packages through `workspace-hack` is the price of feature unification. The exclusions that matter (winit, wgpu, profiling) are already there (`.config/hakari.toml`).
- **One merged thread pool.** Physics, drawing and posing each measured faster on their own pools (`wiki/Architecture/Threading-Model.md`). Oversubscription on 4 cores is already tracked in PI matrix Phase 9 (status 3).
- **A `ClassName::from_name` hash map for speed.** It is a linear scan over about 150 names, but not in any measured hot path. It changes anyway with the aliases in EA01-8; do it then.
