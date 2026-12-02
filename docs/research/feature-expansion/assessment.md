# AE program: architecture, overlap, debt, security, baselines and requirements (Phase 0)

Deliverables 3–7 and 10–11 of Phase 0, on `main` at `51d15fd` (2026-12-02). The feature-by-feature inventory is [inventory.md](inventory.md); the roadmap, order and decisions are [README.md](README.md).

## 1. Architectural dependency map

Where each AE initiative lives, what it builds on, and what has to come first. Solid arrows are hard dependencies (the later work can't be built well without the earlier); dotted arrows are owned elsewhere and only coordinated.

```mermaid
flowchart TD
  R25["R25 schema table<br/>(class metadata, one source)"] --> A01
  R24["R24 Document trait<br/>(editor documents, undo)"] --> A01_7
  A01["AE-01.1 foundations<br/>tags, stats, conditions, factions"] --> A01_2["AE-01.2 items and inventory"]
  A01 --> A01_4["AE-01.4 combat"]
  A01_2 --> A01_3["AE-01.3 crafting, construction"]
  A01_2 --> A01_5["AE-01.5 progression, economy"]
  A01_4 --> A01_6["AE-01.6 game modes"]
  A05["AE-05 cameras<br/>(virtual, ortho, spectator)"] --> A01_6
  A01 --> A02["AE-02 AI<br/>(factions, blackboard)"]
  A01_2 --> A01_7["AE-01.7 authoring<br/>(typed data tables)"]
  A01_6 --> A10["AE-10 multiplayer production"]
  A10 --> A11["AE-11 online services"]
  A01_5 --> A11
  A12["AE-12 publishing<br/>(game manifests, updates)"] --> A13["AE-13 modding"]
  A10 --> A13
  A03["AE-03 localization"] --> A07["AE-07 accessibility<br/>(captions, screen reader)"]
  A04["AE-04 audio events"] --> A07
  A05 --> A15["AE-15 2D/2.5D"]
  AXP["AXP2–AXP8<br/>(cross-platform thread)"] -.-> A08["AE-08 tracked"]
  AXP -.-> A14["AE-14 lightmaps, adaptive quality"]
  AXP -.-> A16["AE-16 web research"]
  AP["AP1–AP9<br/>(physics program)"] -.-> A01_3
  AP -.-> A02
  AP -.-> A15
  SH["Shield 0–11"] -.-> A10
  SH -.-> A13
  A01_6 --> A18["AE-18 reference games"]
  A02 --> A18
  A12 --> A18
```

### Crates each initiative extends

No initiative needs a new top-level runtime. New crates are proposed only where an existing crate would gain a dependency it must not have.

| Initiative | Extends | New crate? | Boundary rules that apply |
|---|---|---|---|
| AE-01 | `gameplay` (systems), `core` (classes), `script` (API), `ui` (inventory widgets), `save`, `net`, `editor` Data Table tab, `blocks-runtime` | No | Systems plug in through `GameSystem` ([game-systems.md](../../architecture/game-systems.md)); server authority for every valuable change |
| AE-02 | `nav` (trees, agents, perception), `gameplay` (squads, schedules), `blocks-runtime` (tree nodes), editor overlays | No | `nav` must stay renderer-free; the server runs agents (R23.1) |
| AE-03 | `core::strings`, `project::strings`, `ui` text drawing, `editor-ui-designer` Strings tab | No | New file formats get `formats.toml` pins (#633) |
| AE-04 | `core::sound`, `audio`, `assets` (sound events), `editor` mixer | No | Decoding off the frame thread (EA05-13) |
| AE-05 | `script::camera`, `render-types::Camera` (AXP1-E projection), player and editor hosts | No | Same camera code in editor Play, player and server-free |
| AE-06 | `editor-advisor`, `project` Asset Check, `perf-report` | No | No second profiler |
| AE-07 | `ui` (accessibility), `core::ui_settings`, `player` (OS bridge) | Possibly a thin `accesskit` adapter inside `player` | `player` must not gain `egui` |
| AE-08 | AXP shells (`player-android` and others) | Owned by AXP | ADR-0056 |
| AE-09 | `procedural`, `terrain`, `project::levels`, `nav` | No | Deterministic from a seed |
| AE-10 | `net`, `server`, `relay`, `steam`, `shield` | No | Shield owns enforcement and admin safeguards |
| AE-11 | One new `online` client crate (R19 §5) | Yes, as R19 already decided | Only crate that talks to Axcenity services (P5) |
| AE-12 | `project` (packing, build profiles), `release`, `updater` patterns | Possibly `game-updater` beside `updater` | Game and engine release lifecycles stay separate |
| AE-13 | `project` (packages), `script` (sandbox), `shield` (signatures), `player` | No (a `mods` module in `project`) | Mods never reach the editor-only `plugins` crate |
| AE-14 | `render`, `scene`, `cook` (lightmap bake), `mesh_edit` (UV unwrap) | No | ADR-0009, ADR-0051 |
| AE-15 | `render` (sprite pass), `scene`, `core` (Sprite, Tilemap classes), `editor` | No | No separate 2D runtime (brief and policy) |
| AE-16 | Report only | — | — |
| AE-17, AE-18 | `docs`, `templates`, `crates/samples`, `editor` Learn | No | Content must be redistributable (ADR-0058) |

## 2. Existing feature overlap

Where the brief asks for something an existing plan already owns. The AE program **tracks** these rows; it doesn't build them again.

| Brief item | Already owned by | AE action |
|---|---|---|
| AE-01.3 structural destruction; AE-02.4 jumping and climbing; R27 swimming, pushing and riding platforms | Advanced physics program AP1–AP3 (thread started 2026-12-02, AP0 now) | Track; AE-01.3 exposes damage hooks only; AE-02.4 nav links carry "jump" and "climb" kinds that AP2 traverses |
| AE-05 vehicle camera; reference game 4 vehicle physics | AP5 | AE-05 provides the camera rig; AP5 the vehicle |
| AE-15.3 2D physics | AP program (rapier3d with locked axes) | Evaluate only |
| AE-08 all of it | AXP1–AXP8 (cross-platform thread; AXP1 merged, AXP2 awaits Paul's go) | Track. AE adds two things AXP's outlines lack: mobile developer tools (AE-08.4, folded into AXP7) and the VR gameplay framework (AE-08.6, after AXP4) |
| AE-10.3 kick, ban, audit trails, rate limiting, security monitoring; AE-12.2 signed builds; AE-13.3 package signatures | Axcenity Shield Phases 4–10 (#691–#698) | Reuse; AE-10.3 adds only roles, a remote admin interface and session moderation on top |
| AE-10.1 load tests, emulation, real-network runs; AE-10.4 server operations | R23 (EA07-10, -12, -13, -14, -15; G13; MP7) | Finish R23's open rows under AE-10 rather than as a separate stream |
| AE-11 all of it | R19 online services design (O1–O9), C12 accounts design | AE-11 is R19's build phase; same IDs kept (O1…) |
| AE-12.2–12.3 game manifests and updates | R19 O1, EA09-08 (R28) | AE-12 builds O1 |
| AE-12.4 Steam and itch upload helpers | EA09-07 (R28) | AE-12.4 |
| AE-17 Learn samples, beginner track, guides | EA09-01, EA09-05 (R28), guides thread | AE-17 |
| AE-02 Lua leaf and blackboard, nav profiles, avoidance | EA05-10, EA05-08, EA05-11 (R27) | AE-02.1, AE-02.3, AE-02.4 |
| AE-04 voice limits and streamed sounds | EA05-13, EA04-18 (R26) | AE-04.1 |
| AE-14.2 dynamic resolution; AE-14.3 GPU-driven drawing, virtual geometry, residency, shader caches | PI-4 (done), native RT/VG/GI evaluation (done: not now), VRAM pass (done), PI-7 | Nothing to build now beyond lightmaps and adaptive per-feature quality |
| AE-06 profiler, advisor, crash reports | Performance Advisor, Profiler, R22.7 (#626) | Extend, don't replace |
| Editor localization | EA09-16 (R28, "later") | Out of AE-03 unless Paul adds it |

### Requirements removed or merged as duplicates

- AE-07 "configurable camera shake" and AE-05.4 "configurable camera shake intensity" are one setting (built in AE-05.4, exposed in AE-07's settings page).
- AE-07 "input remapping" and "adjustable input sensitivity" already exist (`RebindAction`, #657); AE-07 only adds hold/toggle.
- AE-10.2 "join codes" and "password-protected sessions" exist (relay join codes, #587); AE-10.2 puts them behind one sessions interface.
- AE-14.2 "dynamic resolution scaling" exists (PI-4).
- AE-18 reference game 4's vehicle work is AP5's; only the game itself stays in AE-18.
- A separate Gameplay Designer workspace, Audio Studio, Destruction Studio and procedural node graph are not proposed now (each "only if justified" in the brief); see the decisions in the README.

## 3. Technical debt that affects the program

From the engineering audit of 2026-12-01 ([engineering-audit/README.md](../engineering-audit/README.md)), re-checked against merges up to #697. R21 is done and most of R22 is done. These open items matter because AE work would multiply them:

| Debt | Why it matters to AE | Status | Recommendation |
|---|---|---|---|
| Class and property metadata in five hand-kept places (EA01-7, R25) | AE-01 alone adds 15–30 classes or property sets; each would be written five times and drift | Open (the naming thread's alias work is done) | **AE-00.1: build R25's schema table first**, at least for classes AE adds |
| Script API declarations apart from bindings (EA06-01) | Every AE API needs luau-lsp definitions and docs | Open | Generate declarations next to new bindings from AE-00 on |
| No editor `Document` trait; seven copies of dirty, save and undo (EA03-5, R24) | New editors (typed tables, localization table, audio events) would add copies eight to ten | Open | **AE-00.2: build R24's `Document` trait** before AE-01.7 |
| Block kinds in about 11 exhaustive matches (EA06-13) | AE adds blocks for items, combat, AI, cameras | Open | Block-kind registry (R25) before large block additions, or accept the cost for the first few |
| `EditorApp` 188 fields, editor crate regrowing (EA03-13) | New panels land there | Open (R24 ceiling) | New AE editors go into `editor-tools` or their own sub-crates |
| `gameplay` and `blocks-runtime` thin coverage (EA08-9: `blocks-runtime` 21 tests for 13k lines) | AE-01 builds on both | Coverage table exists (#645) | AE-01 sets a coverage floor for `gameplay` |
| Server and editor Run drift (EA05-01) | Game modes and AI must behave the same on every host | Fixed for NPCs (#643); golden `DRIFT` lines in R23 | Every AE system gets a host-parity test |
| No two-machine networking run (G13, MP7) | AE-10 and every multiplayer acceptance criterion | Open, waits for PC and Mac | Schedule early in AE-10 |
| Known test failures kept in the repo (#629) | Honest verification | Done | AE PRs list known failures they didn't cause |

## 4. Security risk assessment

New attack surface the AE program would add, and the rule that keeps each closed. The general rule from the engineering audit stays: anything that crosses a process or machine boundary is validated and bounded where it enters.

| Risk | Where | Severity if ignored | Mitigation built into the plan |
|---|---|---|---|
| Item duplication or loss through retries, reconnects, races or forged events | AE-01.2, AE-01.5, AE-11.2 | High (economies) | Server-only item operations with operation IDs (idempotent), one owner per item, conservation tests (items in = items out), Shield's ledger as a second line |
| Forged combat (damage, range, rate) | AE-01.4 | High | Damage computed on the server only; reuse Shield 2b hit validation with lag compensation; per-weapon rate limits as data |
| Trading scams and partial trades | AE-01.5 | Medium | Two-phase trade with both confirmations and one atomic swap on the server |
| Untrusted mods: code execution, file access, network, resource exhaustion, zip bombs | AE-13 | Critical | Existing Luau allowlist sandbox, memory cap (#597) and watchdog; per-mod capability manifest; no filesystem or network APIs by default; archive limits (#595); mods never run on the authoritative server unless the server lists them; signatures optional (Shield pattern) |
| Remote admin interface | AE-10.3 | Critical | Off by default, loopback only unless configured, verified identity plus role, every action through Shield's audit and caps |
| Online service tokens and credentials | AE-11 | High | R19 P3 (no secrets in projects), short-lived device-bound tokens, OS keychain, one `online` crate |
| Tenant isolation in managed hosting | AE-11.6 | Critical | One game per container, no shared filesystem, egress limits (R19 §4.4); not built before Paul's business decision |
| Game update and DLC tampering | AE-12.3 | High | Signed manifests verified with minisign as the engine updater does; hashes per file; atomic swap with rollback |
| Localization files as an injection path (rich text, huge strings) | AE-03 | Low–Medium | Translations are data: rich-text tags limited to the same subset; length limits; validator in Asset Check |
| Crash report and diagnostic submission leaking personal data | AE-06.5 | Medium | Opt-in, preview of exactly what is sent, paths and user names scrubbed, nothing sent without AE-11's client |
| Lobby passwords and join codes brute force | AE-10.2 | Medium | Existing token rate limits and Shield's address cool-off |
| Procedural generation from untrusted seeds or rules (very large layouts) | AE-09 | Low | Bounds on room counts, recursion and generation time |
| Accessibility bridge exposing UI text to other processes | AE-07 | Low | Only what the game shows, as screen readers expect |

## 5. Performance baseline

**What exists today** (no new runs were made for Phase 0; see "Benchmarks" in the README for why):

| Baseline | Where | Machine | Age |
|---|---|---|---|
| Desert Homestead, Axcenity vs Unity vs Unreal: FPS, 1% lows, VRAM, memory, CPU cores, frame-thread time | [performance-initiative/baselines.md](../performance-initiative/baselines.md), `benchmarks/cross-engine/homestead/results.md` | 9950X3D, RX 9070 XT, Fedora | 2026-11-28 |
| `axcenity-bench-check` (S10k, crowd, streaming, showcase views, S10k with 8 server players) | `benchmarks/baselines.json` | `desktop-9950x3d` (Windows, mid-November, before DirectX 12 default), `desktop-9950x3d-fedora` | Windows stale; Fedora B0 on an unmerged branch |
| Dedicated server CPU and bandwidth with 16 bots | performance-initiative/baselines.md, PI-1 | Cloud container | 2026-11-29 |
| Subsystem tables (physics, scripts, navmesh, replication, UI layout, cooked textures) | [benchmarks.md](../../benchmarks.md) | Mixed | Dated per change |
| Ray tracing vs Unreal | `bench/rt-vs-unreal` records, [Benchmark history](../../../wiki/Performance/Benchmark-History.md) | Fedora PC | 2026-12-01 |

**Gaps the AE program must fill before its own work** (each taken at the start of the subphase that needs it, through the coordinator's PC queue, one pinned bench at a time):

| Baseline | For | How |
|---|---|---|
| A gameplay-heavy scene: 200 NPCs with trees, 64 players' inventories, 500 items in the world | AE-01, AE-02 | New `bench` workload beside S10k, server and client hosts |
| AI scale curve: 10, 100, 500, 1,000 agents; tree ticks, perception rays, nav queries per frame | AE-02 acceptance | Same workload, counts swept |
| Audio under load: 32, 128, 512 simultaneous sounds, CPU and memory | AE-04 | Bench scene with a voice-count sweep |
| UI text: a 2,000-string table, three scripts (Latin, Arabic, CJK), layout time | AE-03 | UI layout bench (exists) with new fonts |
| Real two-machine network: 2, 8, 16, 32 clients, bandwidth, RTT, server CPU, memory | AE-10 (G13, MP7) | PC + Mac (+ VPS when Paul allows) with `axcenity-bots` |
| Low-end desktop record | Every AE acceptance that says "low-end" | Needs a low-end machine (none owned; decision AE-D12) |
| Mobile and VR records | AE-08, AE-14 | AXP2–AXP5 own them |

Conventions to keep: [benchmarks.md](../../benchmarks.md) and the AXP rule — a slowdown over 3% median frame, 5% 1% low or 5% memory on an unchanged scene is investigated before merge; GPU numbers only from real GPUs, never lavapipe; container numbers only compared within one session.

## 6. Third-party dependencies and licensing

The workspace pins every dependency and requires Apache-2.0-compatible licences (`CLAUDE.md`). Candidates, all to be confirmed at each subphase's design step:

| Need | Candidate | Licence | Initiative | Note |
|---|---|---|---|---|
| Plural rules, number, date and currency formatting | ICU4X (`icu_plurals`, `icu_decimal`, `icu_datetime`) with compiled data | Unicode-3.0 | AE-03 | Apache-compatible; data size per locale to measure; alternative is a small hand-written plural table for the 10–15 most used locales |
| Message format | Keep `strings.json`; add `{name}` and ICU-style `{n, plural, …}` | — | AE-03 | Fluent (`fluent-bundle`, Apache/MIT) considered; one more syntax for translators |
| Non-Latin fonts | Noto Sans Arabic, Hebrew, CJK subsets | SIL OFL 1.1 | AE-03 | Redistributable (ADR-0058); CJK size needs subsetting or on-demand fonts |
| Text shaping, bidi, fallback | glyphon / cosmic-text (already in the workspace) | MIT/Apache | AE-03 | No new dependency expected |
| Screen reader bridge | `accesskit`, `accesskit_winit` | MIT/Apache | AE-07 | Windows UIA, macOS, Linux AT-SPI |
| Text to speech | `tts` crate, or the OS through AccessKit | MIT | AE-07 | Optional |
| Loudness metering | `ebur128` | MIT | AE-04 | Small |
| Lightmap UV unwrap | xatlas (C++, via a binding) or an own unwrapper in `mesh_edit` | MIT | AE-14 | Editor-only, like `intel_tex_2` |
| OpenXR | `openxr` | MIT/Apache | AE-08 (AXP4) | AXP's call |
| Metrics endpoint | Hand-written text format, no crate | — | AE-10.4 | Keep `/health` style |
| Container image | Debian slim base, `Dockerfile` | — | AE-10.4, AE-11.5 | Image building is local; no Actions |
| Game updates | Reuse `minisign`, `zstd`, `ureq`, the updater's stage and apply | Already present | AE-12.3 | File-level deltas, no binary diff dependency |
| Tile and level import | Tiled (`.tmx`/`.json`), LDtk (`.ldtk`) formats read by hand | Open formats | AE-15 | Optional importers |
| Web | `wasm-bindgen`, `web-sys`, emscripten for Luau | MIT/Apache | AE-16 | Research only |

No candidate is GPL, and none is needed by an exported game except the ICU4X data, the fonts, AccessKit and `openxr`.

## 7. Hardware and external-service testing requirements

| Need | For | Have it? |
|---|---|---|
| Windows PC (9950X3D, RX 9070 XT) and Fedora on it | Every GPU benchmark, Windows hand checks | Yes (shared queue) |
| MacBook Pro (Apple Silicon) | Second machine for networking, macOS checks, iOS builds | Yes |
| Second PC or VPS on another network, two ISPs | AE-10 real-network and relay runs, AE-11 hosting cost | No (a VPS is paid: Paul's approval) |
| Low-end desktop (integrated GPU, 8 GB) | "Low-end" acceptance criteria | No (decision AE-D12) |
| Game controller (Xbox or PlayStation) | AE-07 navigation, AE-05 cameras | *verify* |
| Screen readers: NVDA (Windows), Orca (Fedora), VoiceOver (Mac) | AE-07 | Free software, on the machines above |
| Pixel 10 Pro XL, iPhone 15 Pro Max, Meta Quest 3 | AE-08 via AXP | Yes; reference low-end devices proposed by AXP |
| Apple Developer account | AE-08.3 (AXP6), store docs | Paul |
| Steam partner account, a real App ID, Valve's `steam_api` | AE-12.4, AE-10.2 Steam paths (EA07-11) | Paul |
| itch.io account and `butler` | AE-12.4 | Paul |
| The Axcenity website repository and a staging deployment | AE-11 | Not attached here; needs access |
| Native speakers or translators for one RTL and one CJK language | AE-03 acceptance | Paul to decide (machine translation is fine for a demo but must be labelled) |

## 8. Verification matrix (applies to every subphase)

Each subphase PR lists which rows ran and where. A row that couldn't run is named as outstanding, never ticked.

| Kind | Default check | Where |
|---|---|---|
| Unit and integration | `cargo test -p <touched crates>` | Cloud |
| Host parity | The same scenario in editor Play, player and `axcenity-test` (and the server where relevant), compared | Cloud |
| Serialization and save/load | Round trip, an older file loads, `formats.toml` pin for any new format | Cloud |
| Undo/redo and reopen | Editor test through `EditorApp` | Cloud (`RUST_MIN_STACK` set) |
| Multiplayer | `net` loopback tests with `--emulate` latency and loss; bots | Cloud; real network on PC + Mac |
| Security | Malformed input tests, fuzzed decoders for new wire messages, permission tests | Cloud |
| Performance | The subphase's baseline row, before and after | PC (pinned) for GPU; container A/B for CPU-only |
| Usability | A beginner walk-through recorded in the PR (steps, what was unclear) | Cloud screenshots; PC hand check |
| Documentation | Topic doc, API docs, wiki page, `python scripts/check-wiki.py` | Cloud |
