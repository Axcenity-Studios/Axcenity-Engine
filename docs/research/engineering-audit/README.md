# Engineering audit and improvement plan (2026-12-01)

Paul's brief of 2026-12-01, "Comprehensive Engineering Audit, Competitive Analysis & Improvement Initiative": review the whole repository against Unreal, Unity, Godot, Roblox Studio and s&box, and find what Axcenity needs to become more capable, maintainable, performant, approachable and production-ready, without chasing feature count. His instruction for the result: **append tasks to the ones that already exist.** So this plan adds no parallel roadmap. Every finding names the existing item it extends (G, R, PI, RP, RT, MP, SH, AXP, QA, REM, ADR), and new work is appended to the competitive roadmap's section 12 as R21–R29.

**Base:** main at `6044416` (2026-11-30). PR #575 (Build Game compiles a fresh player) merged right after and changes none of the findings.

**Method:** nine specialist audits ran in parallel, each reading the real source (not the docs) for its area. A tenth pass re-checked every item of the earlier remediation plan (`docs/engineering/remediation/`, audit of 2026-11-22) against the code. Nothing was built or run for this audit: findings come from reading code, `cargo metadata` and the repository's own measurement records. Every claim cites `path:line`. Each finding has a status code:

| Code | Meaning |
|---|---|
| 1 | Fully implemented and working |
| 2 | Implemented but incomplete |
| 3 | Implemented but architecturally problematic |
| 4 | Experimental or insufficiently validated |
| 5 | Planned but not implemented |
| 6 | Completely missing |
| 7 | Unnecessary or redundant |

Priorities: **P0** correctness, security or data loss · **P1** high value · **P2** medium · **P3** nice to have. Sizes: **S** under a day · **M** 1–3 days · **L** 1–2 weeks · **XL** more.

## Files

| File | What it holds |
|---|---|
| This file | The verdict, the cross-system architecture review, the plan (R21–R29) in proposed order, routing to active threads, and the decisions for Paul |
| [findings.md](findings.md) | All 180 findings in one table: status, priority, size, the existing item each extends, and its plan item |
| [remediation-status.md](remediation-status.md) | Every item of the 2026-11-22 remediation plan (REM-*, REC-*) and its debt register (TD, SEC, BUG, PERF, ARCH, DOC) checked at `6044416` |
| [01-core.md](01-core.md) | Instance tree, class system, properties, signals, serialization, ownership, threading, crate boundaries (EA01) |
| [02-rendering.md](02-rendering.md) | Renderer architecture, frame orchestration, shadows, ray tracing, temporal, culling, GPU resources, the render graph question (EA02) |
| [03-editor.md](03-editor.md) | Editor structure, studios, undo, documents, shortcuts, cameras, accessibility (EA03) |
| [04-assets.md](04-assets.md) | Asset IDs and references, importers, cooking, reimport, validation, packaging, large projects (EA04) |
| [05-runtime.md](05-runtime.md) | Schedule, physics, characters, animation, audio, UI runtime, navigation, AI, terrain, procedural (EA05) |
| [06-scripting.md](06-scripting.md) | Luau runtime, sandbox, API definitions, types, completion, debugger, Blocks and graphs, plugins (EA06) |
| [07-networking.md](07-networking.md) | Transport, replication, authority, prediction, server, relay, Steam, persistence, security, hosting (EA07) |
| [08-perf-testing.md](08-perf-testing.md) | Benchmarks, regression gate, profiling, tests, CI, crash reporting, error handling (EA08) |
| [09-competitive.md](09-competitive.md) | Refreshed parity matrix (with Roblox), what to implement, exclude and differentiate on, first launch to shipped game (EA09) |

Each specialist file also lists its area's **outdated docs** (about 100 in all) and what it **deliberately does not recommend**.

## 1. Verdict

Axcenity's foundations are sound and its feature breadth now matches Godot 4.6/4.7 and passes Roblox Studio as a standalone tool. The arena-based Instance tree (ADR-0002) holds up, and no specialist recommends an ECS. The renderer does not need a full render graph. Luau stays the scripting language. The frame schedule (M1) runs every host from one table. Measurement habits are far better than most young engines (per-pass GPU timers, one report format, stress scenes, comparisons against Unity and Unreal on real hardware).

The gaps are not features. They are:

1. **Trust boundaries and data safety.** Ten P0 security items from the 2026-11-22 remediation plan are still open, and this audit found two more data-loss paths (section 2).
2. **Things that only ever ran on one machine.** No game networking has run between two real computers. The regression gate has baselines for 8 of 42 runs on the current desktop. 345 GPU tests pass silently with no GPU. Performance was checked on one OS and one GPU vendor.
3. **Hand-kept duplication.** The same facts (class metadata, API declarations, services, block kinds, menus, documents and undo, change tracking, crate dependencies) are written in many places and have drifted, causing real bugs (section 4.1).
4. **The path from first launch to a shipped game.** Learn can't open its samples in an installed editor; shipping stops at a zipped folder; a built game can't be debugged; there is no contributor workflow.

| Area | Verdict | Strongest | Top problems |
|---|---|---|---|
| Core ([01](01-core.md)) | Sound | Arena tree, M1 schedule, disciplined runtime error handling | World files reference by name path (EA01-1); seven hand-kept change trackers (EA01-2); class metadata in five places (EA01-7) |
| Rendering ([02](02-rendering.md)) | Well built, well measured | Budgets (ADR-0051), LOD fades, frame pacing, per-pass timing | 2,200-line `draw` with 19 manual rebinds (EA02-01); no static cascade cache (EA02-08); no RT denoiser (EA02-09) |
| Editor ([03](03-editor.md)) | Strong shared kit, weak studio layer | editor-kit, one graph canvas, Ctrl+K, shortcut table | No Studio/Document abstraction (EA03-5) behind lost edits (EA03-3), hover-chosen undo (EA03-1) and unbounded undo memory (EA03-2) |
| Assets ([04](04-assets.md)) | One of the strongest areas | `ax://` IDs with rename-safe references, Asset Check, BC7/BC5 cooking | Export Package drops ID references (EA04-01); every whole-project operation walks `assets/` on the UI thread (EA04-04, -05) |
| Runtime ([05](05-runtime.md)) | Solid for single player and listen servers | One schedule, G3 smoothing, a very complete animation stack | Dedicated server runs no NPCs (EA05-01); camera passes through walls (EA05-03); no path API for scripts (EA05-09) |
| Scripting ([06](06-scripting.md)) | Strong runtime, weak API metadata | Allowlist sandbox, native code, debugger, one runtime for Blocks | No single source of truth for the API (EA06-01, -02); plugins run without trust (EA06-10); debugger hook always on in Play (EA06-11) |
| Networking ([07](07-networking.md)) | Strong design, proven on one machine | Server authority, encryption by default, self-hostable relay | Self-asserted UserId (EA07-1); player data wiped by NaN (EA07-2); Collaborate path traversal (EA07-16) |
| Perf and testing ([08](08-perf-testing.md)) | Excellent tools, weak enforcement | `core::bench`, `perf-report`, bots, real-hardware comparisons | Gate rarely has baselines and judges medians only (EA08-1, -2); silent GPU tests (EA08-3); main goes red unnoticed (EA08-4) |
| Competitive and DX ([09](09-competitive.md)) | Feature parity reached | Apache-2.0 with no gatekeeper, Git-friendly Studio workflow, the safest local MCP server among the peers | Learn broken when installed (EA09-01); no community workflow (EA09-02); shipping stops at a folder (EA09-06 to -11) |

Findings by priority: 5 P0, 47 P1, 96 P2, 32 P3. By status: 78 are code 3 (implemented but problematic), 54 code 2, 25 code 6, 9 code 4, 8 code 5, 4 code 7, 2 code 1.

## 2. The earlier remediation plan was never acted on

An engineering audit on 2026-11-22 (`docs/engineering/audit/`, commit `8f4c2420`) wrote a 39-item remediation plan with a six-phase test-first roadmap (`docs/engineering/remediation/`). Nothing outside `docs/engineering/` links to it, no ID from it appears anywhere else, and its README still says implementation awaits approval. At `6044416`:

- **4 fixed, 7 partly fixed, 28 still open** ([remediation-status.md](remediation-status.md)). Everything fixed was done by other work (the QA audit, PI-3, PI-12, PI-16, PI-17) without referring back to it.
- **All eight Phase 1 security items are still open**, with the cited lines often unchanged: Collaborate host path traversal (REM-P0-04), plugins running on project open (REM-P0-05), self-asserted UserId reaching the admin console (REM-P0-06), a plaintext password fallback (REM-P0-07), the GitHub token sent to any HTTPS remote and git option injection (REM-P0-08), live MCP clients declaring their own privileges (REM-P0-09), `Arena::insert_at` allocating whatever a peer sends (REM-P0-10) and the debugger's `unsafe` stack handling (REM-P0-11).
- REM-P0-03 (`ci.yml` passes a removed feature) and REM-P0-13 (relay write race) are open; REM-P0-12 (NaN in saves) is fixed only for plain numbers.

This plan therefore **keeps the REM IDs** and puts the open ones first (R21), and the docs map now links the old audit so it can't be lost again. `docs/architecture/networking.md:126` describes the plaintext fallback (REM-P0-07) as intended LAN behaviour; that sentence changes with the fix.

## 3. What is deliberately kept

These were weighed on the evidence and kept. Each specialist file explains its own.

- **No ECS** (ADR-0002). Clone-for-Play, network IDs, stale-safe lookups and the M2 index cover what an ECS would buy; side tables already follow who reads the state.
- **No full render graph** (ADR-0009). wgpu places barriers itself and can't alias transient memory, so the two big wins of Unreal's RDG and Unity's RenderGraph aren't available. What is justified is smaller: one bindings key checked per frame and the frame split into phases (EA02-01). ADR-0009's revisit trigger has fired and its re-evaluation should be recorded (EA02-02).
- **L1 typed property slots stay "not now"** (lookups measured at about 9% of an S10k frame). The schema table (EA01-7) comes first and is L1's prerequisite anyway.
- **Luau stays**; one runtime for Blocks, graphs and scripts; no native plugin ABI.
- **No hosted service becomes mandatory.** The first optional hosted pieces should remove friction without lock-in (a public relay, update hosting on any static host), following R19's principles P1–P5.
- **No QUIC/WebRTC transport, mesh networking or host migration now** ([07](07-networking.md)); no vendor-hosted AI assistant, storefront, paid marketplace, web export before AXP1, or console work ([09](09-competitive.md)).
- **No global switch from `Result<_, String>` to typed errors.** About 200 library sites, mostly at file and CLI boundaries where the message is the product. New public APIs that callers branch on use thiserror enums, as `core` and `save` do.

## 4. Cross-system architecture review

The specialists' findings share nine patterns. Fixing the pattern, not each instance, is what makes the engine easier to maintain.

### 4.1 One fact, many hand-kept copies

| Fact | Where it is copied | Real bug it caused | Finding |
|---|---|---|---|
| Class and property metadata (types, docs, enums, read-only rules, editor sections) | `core/class.rs`, `script/definitions/docs.rs`, editor `properties/groups.rs` and `values.rs`, `script/types.rs`, `world_file.rs` | Enum lists twice; any `"Enum.Item"` text accepted in world files | EA01-7 |
| Script API declarations (methods, value types, libraries) | `definitions/tables.rs` apart from the Rust bindings; checked one way only | `gameplay`'s methods documented in `script` | EA06-01 |
| Services, globals, keywords | Four service lists, selene `axcenity.yml`, highlighter keywords | `game.PhysicsService` errors while `GetService("PhysicsService")` works | EA06-02, EA06-03 |
| Block kinds (209) | About 11 exhaustive matches across 7 files, a 2,014-line `write_statement`, a 1,725-line `sections()` | — | EA06-13, EA03-12 |
| Lua emission | Block translator and the UI Event Graph's own node catalogue and emitter | — | EA06-14 |
| Documents, dirty flags and undo | Seven copies; a tracker plus a separate save list | Tree Studio and Character Studio tab edits lost with no prompt | EA03-11, EA03-3 |
| Change tracking in `World` | Seven mechanisms updated by hand in every mutator | `set_prefab` updates none, so Collaborate drops prefab links | EA01-2 |
| Menus | Header menus and the macOS native menu written twice, plus ribbon and palette tables | — | EA03-14 |
| Orbit cameras | Nine copies, three meanings of the right mouse button | — | EA03-7 |
| Crate dependencies | `docs/architecture/crates.md` and the wiki against the manifests | 12 rows wrong; `render → core` forbidden edge present but unchecked | EA01-6, EA01-5 |
| Persisted formats | `releases/formats.toml` tracks 5 of about 25 | A format can change with no `breaking` entry | EA01-9 |

The fix in every row is the same: one table or trait that the others read, plus a check script or test that fails on drift. This is R25 (metadata), R24 (documents, menus, cameras) and R22 (crate and format checks).

### 4.2 God objects and regrowing files

- `EditorApp` has 188 fields and every studio is wired into about 12 places of it (EA03-5, EA01-14). The editor crate is 218k non-test lines, about a quarter of the engine, and grew after G11 was marked done (EA03-13).
- `ScenePipeline` has 152 fields and a 2,200-line `draw` (EA02-01); `Network` has 45 fields (EA07-19); `ScriptRuntime` has 132 public methods and 38 `take_*` drains (EA01-15).
- 16 non-test files are over 2,500 lines; six are over 4,000 (`script/definitions/docs.rs` 6,629, `definitions/tables.rs` 5,063, `renderer/scene.rs` 4,762, `blocks-runtime/lib.rs` 4,415, `blocks-runtime/translate.rs` 4,148, `core/class.rs` 4,096). Files split in Phase 6 (#191) have regrown and nothing warns (EA03-20): `block_editor.rs` went from 2,252 to 3,984 lines.

Recommendation: a file-size and field-count guard in the local check (R22), a numeric ceiling for G11 (R24), and the per-area splits each specialist lists. No split without a reason beyond size: each split in this plan also removes a duplication or a manual rule.

### 4.3 Hosts that drift apart

The schedule table is shared, but which steps run where is not checked against intent. The dedicated server runs no NPC, Humanoid `MoveTo` or animation steps, while editor Run does and `play-mode.md` says Run behaves like the server (EA05-01). Games pass every test in the editor and break only on `axcenity-server`. R23 makes the golden schedule tests state the intended differences as `DRIFT` lines with reasons.

### 4.4 Input from peers, hosts and projects is trusted

Self-asserted UserId (EA07-1), host-supplied paths (EA07-16), peer-supplied arena indexes (EA01-3), seat claims (EA07-4), unbounded RemoteFunction queues and `Hello` sizes (EA07-5, -7), project plugins that run on open (EA06-10), archives without bomb limits (REM-P1-02), live MCP clients that declare their own mode (REM-P0-09). One rule closes all of them: **anything that crosses a process or machine boundary is validated and bounded where it enters.** R21 adds randomized-input tests for `net`'s decoders (EA08-10) so the rule stays true.

### 4.5 Unbounded memory

Undo keeps whole-World and whole-mesh copies with no budget (EA01-4, EA03-2: about 33 MB a step at 10k parts, about 3 GB for 200 sculpt strokes). Asset, derived and audio caches never evict (EA04-21, REM-P1-06). Luau has no memory cap and editor Play runs in the editor's process (EA06-12). Duplicate detection holds whole files per size bucket (EA04-02). Each gets a budget with a Settings value and a line in the Profiler's Memory tab.

### 4.6 Blocking work on the UI thread

Asset Check reparses every model from source (EA04-04); the Assets panel walks `assets/` every 2 s although the file watcher already reports changes (EA04-05); Properties picks files through blocking system dialogs (EA03-10); MCP `game_run` plays up to 60 s in a loop on the editor thread (REC-P3-03). Nothing has been measured above a few hundred assets, so R26 starts with a 1k/10k/50k-asset benchmark (EA04-22) and sets targets from it.

### 4.7 Crate boundaries and build cost

No cycles, and the core invariants hold (`player` has no `editor`, `egui` or `blocks` dependency; egui appears only in `editor` and `editor-*`). Three edges cost rebuild time: `render → perf-report → core`, so every `core` edit rebuilds the renderer (EA01-5); `collab` links the whole multiplayer stack, rapier and Luau included, for two items (EA01-12); `ui`, `scene` and every editor panel compile against wgpu because `DrawList` lives in `render` (EA01-13). `Cargo.lock` has 807 packages and 53 resolved at more than one version, including five `glam` versions (four through `nalgebra` via the vendored rapier) and three each of `syn`, `hashbrown`, `getrandom` and `windows-sys`; worth a look when rapier is next upgraded (EA05-20), not before.

### 4.8 A green run proves less than it looks

345 GPU tests return early as passes with no adapter (EA08-3). The list of known failures lives in agents' notes, not the repo, and release tags run no workspace tests (EA08-4). `check-platform` has drifted from `ci.yml` (EA08-5). Wall-clock assertions, 90 hard-coded ports and GPU contention make three classes of flaky test (EA08-6). The doc-test step runs zero doc tests (EA08-20). Crash logs exist only in the player and have no backtrace (EA08-7). Coverage has never been measured; `blocks-runtime` has 21 tests for 13,180 lines and `editor-ui-designer` 53 for 14,750 (EA08-9).

### 4.9 Documentation drift

About 100 outdated-doc entries, listed per area. The ones that mislead most: `play-mode.md` (Run behaves like the server), the wiki's agent avoidance (there is none), the competitive roadmap §9 and §11.1 (luau-lsp bundled, motion matching built, ray tracing and network security shipped), ADR-0052 still "Proposed" though it ships everywhere, `crates.md` and `System-Dependencies.md` (12 wrong rows), and crate `CLAUDE.md` files of 9–18 KB against the 10-line rule (EA03-19). The check scripts in R22 catch the mechanical ones; the rest are fixed by the work item that touches them.

## 5. The plan: R21–R29, in proposed order

Each item is appended to the competitive roadmap's section 12 (rows 21–29). Every task inside keeps the ID of the finding and of the existing item it extends. Acceptance criteria are in each finding. **Nothing large starts before Paul approves this plan.**

| Order | Item | What | Findings (P0/P1/P2/P3) | Size | Owner |
|---|---|---|---|---|---|
| 1 | **R21 Trust boundaries and data safety** | The open REM Phase 1–2 items plus the new data-loss and abuse findings | 21 (5/12/4/0) + 18 open REM items | about 3 weeks | This thread, one small PR per fix |
| 2 | **R22 Verification you can trust** | Fail GPU tests without a GPU when asked, known failures in the repo, one local check matching `ci.yml`, crash logs for editor and server, crate and format checks, file-size guard, community files | 15 (0/5/8/2) | about 2 weeks | This thread |
| 3 | **R23 Dedicated server parity and operations** | NPCs, perception and animation on the server; server as a service; shipped server binaries; network emulation and the first real two-machine and internet runs (G13, MP7) | 16 (0/6/8/2) | about 3 weeks plus PC/Mac time | This thread; PC runs through the benchmark thread's queue |
| 4 | **R24 Editor documents and undo** | A Studio/Document trait (CW3.1's), one undo router with menu and history, undo memory budget, one `OrbitCamera`, G11 reopened with a ceiling | 18 (0/7/10/1) | about 4 weeks | This thread |
| 5 | **R25 One source of truth for API and class metadata** | A schema table in `core`, class-name aliases at one choke point, declarations generated next to bindings, typed definitions, a block-kind registry | 21 (0/1/14/6) | about 4 weeks | This thread with the naming thread (EA01-8, EA06-02 go there now) |
| 6 | **R26 Asset pipeline at project scale** | A large-project benchmark first, then indexes off the UI thread, path-independent caches, reimport with saved settings, case checks, provenance that travels, streamed audio | 20 (0/4/12/4) | about 3 weeks | This thread; cooking-in-build goes to the Build Game thread |
| 7 | **R27 Game feel and gameplay depth** | Camera collision, look settings, a path API, pushing and riding, root motion through the controller, nav profiles and avoidance, extensible behavior trees, swimming | 16 (0/2/9/5) | about 4 weeks | This thread |
| 8 | **R28 First launch to shipped game** | Learn samples in packages, one beginner track, shipping polish and store upload helpers, game updates (O1), Steam achievements and cloud saves, debugging a built game, smaller builds | 18 (0/3/13/2) | about 4 weeks | Build Game and guides threads for their parts |
| 9 | **R29 Renderer frame structure** | Frame phases with one bindings key, acquire the swapchain late, keep pipelines the renderer keeps, texture slot limits, mip bias under upscaling, RT denoiser, ADR-0009 re-evaluation, crate edge fixes | 13 (0/1/8/4) | about 3 weeks | This thread after the perf thread's PI-18 work settles |
| — | **Performance items** | 21 findings appended to existing PI items (gate baselines and worst-frame judging, editor startup in the gate, Tracy spans, cascade cache, GPU-resident instances, animation LOD) | 21 (0/6/10/5) | — | Performance initiative thread |

The order puts what can lose data or be exploited first, then what makes every later change trustworthy, then Paul's standing priority (multiplayer), then the structural work that the most findings depend on. R26–R29 are independent of each other and can run in parallel once R22 is in.

### R21 — Trust boundaries and data safety (first)

Small PRs, each with a red test first, in this order. REM items keep their IDs; the details and RED/GREEN steps for them are already in `docs/engineering/remediation/TDD_IMPLEMENTATION_ROADMAP.md` Phases 1–2.

| # | Task | IDs | Size |
|---|---|---|---|
| 21.1 | Check every host-supplied path in Collaborate's Welcome and Mirror | REM-P0-04, EA07-16 | S |
| 21.2 | Project plugins start only after the person trusts the project (per-project, remembered) | REM-P0-05, EA06-10 | M |
| 21.3 | Player identity: device key per player, pinned by the server on first sight (reusing Collaborate's Ed25519 keys); console and saves keyed by the verified ID | REM-P0-06, EA07-1 | M |
| 21.4 | No plaintext password fallback; password check after the token rate limit | REM-P0-07, REM-P1-04, EA07-6 | S |
| 21.5 | GitHub token only to its host; `--` before user arguments; binary-safe `Git::show`; credential newline check | REM-P0-08 | M |
| 21.6 | Live MCP endpoint file private, CSPRNG token, mode chosen by the editor not the client | REM-P0-09 | S |
| 21.7 | `Arena::insert_at` refuses far indexes; protocol violation counted | REM-P0-10, EA01-3 | S |
| 21.8 | Debugger: check stack capacity before every C call; hook installed only while breakpoints, steps or pauses exist (lets `--!native` run in Play) | REM-P0-11, EA06-11 | M |
| 21.9 | Non-finite Vector3, Color3 and CFrame never saved; a damaged player file is kept and reported, never overwritten | REM-P0-12, EA07-2 | S |
| 21.10 | Tree Studio and Character Studio tab in the document tracker; studio documents closed on project switch | EA03-3, EA03-4 | S |
| 21.11 | World-file references by `[name, nth]` (world format 3 with migration) | EA01-1 | M |
| 21.12 | Export Package resolves `ax://` IDs; streamed duplicate hashing | EA04-01, EA04-02 | S |
| 21.13 | Relay: one writer per host connection, Bind rate limit, splice metering | REM-P0-13, REM-P1-01, EA07-8 | M |
| 21.14 | Archive unpackers bounded (size, count, ratio, symlinks) | REM-P1-02 | S |
| 21.15 | Seat claims checked by distance and `Disabled`; RemoteFunction queue bounded with `InvokeClient` timeout; `Hello` bounded; LAN discovery answers only local addresses | EA07-4, -5, -7, -9 | M |
| 21.16 | Server `--data` moves saves and replays too, with a lock file | EA07-3 | S |
| 21.17 | Luau memory cap per script context, set for editor Play and games | EA06-12, REC-P3-02 | S |
| 21.18 | Small correctness bugs: re-setting a Material keeps tuned values; `game.PhysicsService` | EA01-11, EA06-03 | S |
| 21.19 | `ci.yml` drops the removed feature | REM-P0-03 | S |
| 21.20 | Randomized-input tests for `net` decoders and the remaining REM Phase 2 items (CSG recursion, `Driven::step` wraparound, terrain job panics, UI `%` padding, CI download checks) | EA08-10, REM-P1-07, REM-P2-01, REM-P2-02, REM-P1-08, BUG-005 | M |

**Exit:** every REM P0 and P1 item fixed or explicitly deferred by Paul, each with a test that failed before the fix.

### R22 — Verification you can trust

| # | Task | IDs |
|---|---|---|
| 22.1 | `AXCENITY_REQUIRE_GPU=1` makes the 345 GPU tests fail instead of skipping; the local check sets it on machines with a GPU | EA08-3 |
| 22.2 | Known failures listed in the repo with an owner and a reason; release tags run the workspace tests | EA08-4 |
| 22.3 | One `scripts/check` that matches `ci.yml` step for step (format, hakari, clippy, tests, wiki, platform) | EA08-5, REM-P0-03 |
| 22.4 | `scripts/check-crates.py` (cargo metadata, no build): forbidden edges checked transitively, `crates.md` diffed against manifests; file-size and field-count guard | EA01-6, EA03-20 |
| 22.5 | Every persisted format in `formats.toml` with a pin test (about 15 more) | EA01-9 |
| 22.6 | Flaky tests: time budgets moved to benches, ports from the OS, GPU tests serialized | EA08-6, QA-028, QA-029 |
| 22.7 | Crash logs with backtraces for the editor, server and player; wgpu device-loss and uncaptured errors logged | EA08-7 |
| 22.8 | Coverage measured once per crate and recorded; floors for thin crates (`blocks-runtime`, `gameplay`, editor sub-crates) | EA08-9 |
| 22.9 | Doc tests actually run, or the step is removed | EA08-20 |
| 22.10 | Golden images: more scenes and a perceptual metric (rendering thread) | EA08-17 |
| 22.11 | Missing audio device: Play runs silent with one warning | EA08-18 |
| 22.12 | Community files: CONTRIBUTING, Code of Conduct, issue and PR templates, a real SECURITY.md, private vulnerability reporting; one repository identity in code and docs, the updater included | EA09-02, EA09-03 |

### R23 — Dedicated server parity and operations

The dedicated server runs `humanoids`, `agents.step`, `agents.sensed` and NPC controllers, and an opt-in animators step for server events and hitboxes (EA05-01, EA05-07); perception senses every player (EA05-02); SIGTERM shutdown, health check, structured logs and an admin console (EA07-12, REM-P1-03); server, relay and collab-server in releases and a server target in Build Game (EA07-13, with the Build Game thread); `--emulate` latency and loss for bots and the server, then G13 (16–32 clients), MP7 (PC and Mac), a relay on a VPS across two ISPs, pulled cable and sleep/wake (EA07-10); the Steam backend run against Valve's real library before any Steam game ships (EA07-11); chunked join snapshots (EA07-14); a shared persistence seam for several servers (EA07-15); versioned protocol specs so others can host (EA07-17); Collaborate through `axcenity-relay` (EA07-18); `Network` split (EA07-19). Later: prediction for owned assemblies and projectiles (EA07-20, MP6b, Paul's call), per-player visibility (EA07-21), IPv6 (EA07-23), adaptive interpolation delay (EA07-24).

### R24 — Editor documents and undo

Build the `Document` trait CW3.1 planned (save, dirty, close, project switch, undo stack, title) and move the seven copies onto it (EA03-5, EA03-11, EA03-15). On top of it: one undo router that follows keyboard focus, not hover, with Edit ▸ Undo and Undo History showing the focused document (EA03-1); a history memory budget, diff steps instead of whole-World copies, and mesh deltas for sculpting (EA01-4, EA03-2); prefab links journaled (EA01-2). Then one `OrbitCamera` with a navigation-scheme setting (EA03-7), all shortcuts through the table (EA03-6), menus from one table (EA03-14), one Open action and an in-editor asset picker (EA03-10, EA03-16), keyboard movement between panels and labelled canvases (EA03-17), revision-checked bookkeeping and no app mutation while drawing (EA03-8, EA03-9). Reopen G11 with numbers: `EditorApp` fields and editor non-test lines recorded per release with no growth over two releases; next moves `character_workspace`, `animation` and `block_editor`, which depend on little outside the kit (EA03-13, EA01-14). The editor's `CLAUDE.md` back to the 10-line rule (EA03-19).

### R25 — One source of truth for API and class metadata

A static `PropertyInfo` table per class and an `ENUMS` registry in `core`, read by `script`, `editor`, `project` and `net`; storage unchanged (EA01-7, L1 step 0). Class and property aliases at one choke point in `ClassName::from_name` and `is_a`, so saves, replays, version snapshots and Collaborate journals keep loading after the rename (EA01-8: **send to the naming thread now**, before renames ship). Script declarations generated next to their bindings and checked both ways; one table of services, globals and keywords that selene, the highlighter and completion read (EA06-01, EA06-02). Typed definitions: class hierarchy, typed `GetService` and lookups, typed signals (EA06-04, EA06-05); one luau-lsp platform everywhere, plugin and spec files checked with their own globals, the plugin `.d.luau` generated and in the API Reference (EA06-06 to -08); plugins can run editor commands (EA06-09); luau-lsp in LSP mode (EA06-15); `Script.Enabled` and `warn` (EA06-16). A block-kind registry so a new block is one entry, shared with the UI Event Graph's emitter (EA06-13, EA06-14, EA03-12). Smaller: property docs per base class (EA06-17), behavior-tree and dialogue kinds defined once (EA06-18), a formatter (EA06-19), `ScriptRuntime` host requests through one outbox (EA01-15), `GameSystem` registering frame steps (EA05-17).

### R26 — Asset pipeline at project scale

First the 1k/10k/50k-asset generator and timings (EA04-22, with PI-8), then: Asset Check and the Assets panel off the UI thread with a persistent index fed by the file watcher (EA04-04, EA04-05); incremental cooking, an ID index updated per sidecar, refreshed cooked stamps, caches keyed by content not path (EA04-06 to -09); references in CSS, scatter palettes and project JSON tracked, and IDs for project JSON assets (EA04-11, EA04-12); moved-without-sidecar and orphan sidecars reported, deterministic first-time IDs (EA04-13, EA04-14); Reimport with saved settings (EA04-15); a case-mismatch check (EA04-16, tell the AXP thread); vertex colours, compressed glTF, emissive strength (EA04-17); audio import settings and streaming for long sounds, decoded off the frame thread with a voice limit (EA04-18, EA05-13, REM-P1-06); disk-cached thumbnails including models (EA04-19); linear-space and renormalized mips (EA04-20); project validation rules and a "what does this use" view (EA04-23, EA04-24); provenance stored where it travels (EA04-03).

### R27 — Game feel and gameplay depth

Camera collision (EA05-03) and look sensitivity, invert-Y and stick speed (EA05-04) first: they are the most visible defects in the third-person template. Then a script path API with the naming thread's alias (EA05-09); pushing dynamic bodies and riding moving platforms (EA05-05); root motion through the controller on the server (EA05-06); nav profiles with agent radius, links and avoidance, and one NPC movement system (EA05-08, EA05-11); behavior trees with a Lua leaf and a blackboard (EA05-10); swimming, buoyancy and water volumes (EA05-19); runtime UI layout kept across frames (EA05-15); terrain ground materials (EA05-23); deterministic foliage placement (EA05-18). Housekeeping: shared host glue (EA05-14), file splits (EA05-16), upstream the rapier patch (EA05-20), motion-matching search off the frame thread (EA05-21), gamepad backend out of `ui` (EA05-22, with AXP).

### R28 — First launch to shipped game

Learn samples shipped in packages (EA09-01); one "make and share your first game" track with progress (EA09-05) and the HTML guides linked, GitBook config fixed (EA09-04), both with the guides thread; models cooked in builds and unused assets left out by option (EA04-10, EA04-25, EA09-17) and shipping polish (own `.exe` icon, installer, signing hooks; EA09-06) with the Build Game thread; store upload helpers for Steam and itch (EA09-07); game updates (O1, EA09-08); Steam achievements, stats and cloud saves (EA09-09); an optional public relay (EA09-10, Paul's decision under ADR-0026); attaching the debugger and profiler to a Development build (EA09-11); "open in external editor" and DAP (EA09-12); MCP `game_run` with input and an end screenshot (EA09-13); a static signed index for CC0 assets and plugins (EA09-14); signed editor installers (EA09-15); editor localization later (EA09-16); the competitive docs refreshed (EA09-18).

### R29 — Renderer frame structure

Split `ScenePipeline::draw` into phases with one bindings key checked per frame instead of 19 manual `bind_frame()` calls, and add the rule to the Add-a-Render-Feature recipe (EA02-01, EA02-15); record ADR-0009's re-evaluation (EA02-02); acquire the swapchain image after the CPU work (EA02-03, ADR-0052); keep surface-shader pipelines for what the renderer keeps (EA02-04, ADR-0051); fix texture-slot reuse under the 16-texture limit (EA02-06, ADR-0036); measure the uber-shader's register cost on the desktop (EA02-07); a temporal denoiser for ray-traced shadows (EA02-09, RT1); mip bias under TAA upscaling (EA02-10, G9); turn TAA on in presets that use ray tracing (EA02-16). Crate edges: move `core::bench` into `perf-report` (EA01-5), `DrawList` into `render-types` (EA01-13), and `collab`'s two wire items below `net` (EA01-12).

## 6. Routing to the active threads

| Thread | Findings sent to it | Why there |
|---|---|---|
| Performance initiative | EA08-1, -2, -11, -12, -13, -16, -19 (gate baselines, worst-frame judging, editor startup, Tracy spans, `dist` profile); EA01-10 (O(N²) bulk destroy, PI-13); EA02-08 (static cascade cache), EA02-11 (first-sight stalls, PI-7), EA02-12, -13, -14 (PI-16 remainder); EA04-21 (cache eviction); EA05-12 (animation LOD); EA05-21; EA07-22 (serialize once, PI-12); EA03-2 and EA03-8 for its editor row | It owns PI-0..PI-18 and CPU-side engine performance |
| Benchmark and RT-vs-Unreal | EA02-05 (GPU pass labels), EA02-07 (register cost), EA08-14 (one OS, one GPU vendor), EA08-15 (stale public numbers) | It owns pinned desktop GPU runs |
| Roblox-likeness rename | EA01-8 (class and property aliases at one choke point, before renames ship), EA06-02 (one alias table every tool reads), EA03-18 (two tools named "Character Studio"), EA05-09 (path API name) | Renames are in flight there |
| Game build and export | EA04-10 (models not cooked), EA04-25 (ships all of `assets/`), EA09-06, EA09-17, EA07-13 (server target), EA01-9 (formats), EA04-04 (pre-build check off the UI thread) | It owns Build Game |
| AXP cross-platform | EA04-16 (case-mismatched references), EA05-22 (gamepad backend), EA08-14 | Platform work |
| Guides | EA09-04, EA09-05 (docs text and the beginner track) | It writes guides |

## 7. Decisions for Paul

Approving the plan approves these defaults. Each can be changed on its own.

| # | Decision | Default (recommended) | Why |
|---|---|---|---|
| D1 | Player identity (21.3) | Device keys pinned by the server on first sight, reusing Collaborate's Ed25519 keys; Steam IDs when Steam is on | Works for LAN, direct and relay games with no account service |
| D2 | Project plugin trust (21.2) | Ask once per project before any plugin runs, like VS Code's Workspace Trust; remembered per project | Opening someone's project should not run their code |
| D3 | Release tags run the workspace tests (22.2) | Yes, as a step of the existing release workflow; no new trigger | Within the policy's release-tag scope; no extra Actions spend outside releases |
| D4 | Community files and private vulnerability reporting (22.12) | Add the files; turn on private reporting in GitHub settings (Paul does that switch) | Prerequisite for outside contributors and security reports |
| D5 | Reopen G11 (R24) | Yes, with a ceiling: no growth of `EditorApp` fields or editor lines over two releases | The editor kept growing after G11 was marked done |
| D6 | World format 3 (21.11) | Yes, with a migration; old files keep loading | Fixes silent reference corruption |
| D7 | Optional public relay (R28) | Plan it as the first optional hosted service, self-hostable and off by default; build only on your go | Removes the "need Steam or a server" step without lock-in |
| D8 | Prediction for owned assemblies (EA07-20, MP6b) | Stays your call, after R23 | XL and changes the authority model |

## 8. How this appends to existing work

- **Competitive roadmap section 12** gets rows 21–29 pointing here; section 11.1's stale rows are listed in [09](09-competitive.md) and refreshed under R28 (EA09-18).
- **Remediation plan** IDs (REM, REC, TD, SEC, BUG, PERF) are kept and their status recorded in [remediation-status.md](remediation-status.md); `docs/README.md` now links it.
- **PI items** keep their owner; this plan only adds evidence to them (section 6).
- **QA findings** QA-025, QA-028 and QA-029 continue in R22.6.
- New IDs: findings `EA<area>-<n>`, plan items R21–R29 with tasks `21.1`, `21.2` and so on.
