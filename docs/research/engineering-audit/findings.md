# All findings (2026-12-01)

Every finding of the [engineering audit](README.md), in one table. **Status** uses the codes 1–7 from the README; **Extends** is the existing item the finding belongs to, in the specialist's words; **Plan item** is where it sits in the plan (R21–R29, or **PI** for the performance initiative thread, or **—** for a strength with nothing to do). The ID links to the specialist file with the evidence, impact, recommendation and acceptance criteria.

| ID | Finding | Status | Priority | Size | Extends (existing item) | Plan item |
|---|---|---|---|---|---|---|
| [EA01-1](01-core.md) | World-file Instance references silently retarget through same-named siblings | 3 | P1 | M | NEW (world format; ADR-0016) | R21 |
| [EA01-2](01-core.md) | Seven change-tracking mechanisms kept by hand; `set_prefab` updates none, so Collaborate never syncs prefab links | 3 | P1 | M | Collaborate (ADR-0020, TC2) / NEW | R24 |
| [EA01-3](01-core.md) | `Arena::insert_at` allocates up to the index a peer sends | 3 | P1 | S | NEW (network hardening; route to the networking/security specialist; MP3 limits follow-up) | R21 |
| [EA01-4](01-core.md) | Undo history has no limit and keeps whole-World copies | 3 | P1 | M | NEW (editor; benefits from L1) | R24 |
| [EA01-5](01-core.md) | `render` links `core` through `perf-report`, breaking ADR-0003's "no engine crates" | 3 | P2 | S | M8 / ADR-0003 | R29 |
| [EA01-6](01-core.md) | Forbidden crate edges are documented but only one is checked; `crates.md` disagrees with 12 manifests | 2 | P2 | S | ADR-0001 / `scripts/check-platform.sh` | R22 |
| [EA01-7](01-core.md) | Class and property metadata is spread over at least five places | 3 | P2 | L | L1 (as its step 0: schema without the storage change) / naming thread | R25 |
| [EA01-8](01-core.md) | Class-name aliases need one choke point in `core`: class names are persisted where the project upgrade can't reach | 5 | P1 | M | Naming thread (ADR-0055, `docs/research/naming.md` PR 3) | R25 |
| [EA01-9](01-core.md) | `formats.toml` tracks 5 of about 25 persisted formats | 2 | P2 | S | NEW (release tooling; Build Game thread) | R22 |
| [EA01-10](01-core.md) | Bulk destroy is O(N²) in a flat parent | 3 | P2 | S | PI-13 (scaling limits) | PI |
| [EA01-11](01-core.md) | Re-setting a Material resets custom Metalness and Roughness | 3 | P2 | S | NEW (QA follow-up) | R21 |
| [EA01-12](01-core.md) | `collab` pulls in the whole multiplayer stack for two items | 3 | P3 | S | ADR-0020 / NEW | R29 |
| [EA01-13](01-core.md) | The draw-list contract lives in the GPU crate | 3 | P3 | M | M8 / ADR-0003 | R29 |
| [EA01-14](01-core.md) | Editor monolith still growing after G11 was marked done | 2 | P2 | XL | G11 / L6 (editor specialist owns this) | R24 |
| [EA01-15](01-core.md) | `ScriptRuntime` is the hub for every host side effect | 2 | P3 | M | L7 | R25 |
| [EA02-01](02-rendering.md) | Frame orchestration: one 2,200-line `draw`, a 152-field `ScenePipeline`, and 19 manual rebind sites | 3 | P2 | M | ADR-0009 / L8 (the maintainability revisit), organize skill | R29 |
| [EA02-02](02-rendering.md) | Is a render graph justified now? Not as a full RDG. ADR-0009's revisit trigger has fired and should be recorded. | 7 | P3 | S | ADR-0009 / L8 | R29 |
| [EA02-03](02-rendering.md) | The swapchain image is acquired before the CPU's frame work | 3 | P2 | M | ADR-0052 (frame pacing, its "just in time" refinement) | R29 |
| [EA02-04](02-rendering.md) | Surface-shader pipelines are freed after 600 frames, even in a renderer that keeps what's undrawn | 3 | P2 | S | ADR-0051, PI-7 (the host's screen spikes) | R29 |
| [EA02-05](02-rendering.md) | GPU pass timings are attributed to the wrong labels | 2 | P2 | S | PI-2 / PI-2b, benchmark thread | PI |
| [EA02-06](02-rendering.md) | The material binding layout reuses texture slots under wgpu's default limit of 16 sampled textures | 3 | P2 | L | PI-14 #4 (bindless) follow-up, ADR-0036 (character shading models) | R29 |
| [EA02-07](02-rendering.md) | One uber-shader serves six shading models through uniform branches, and its register cost has never been measured | 4 | P2 | M | NEW (GPU measurement through the benchmark thread) | R29 |
| [EA02-08](02-rendering.md) | Far sun cascades are drawn from scratch on their turn; static casters are not cached | 5 | P1 | L | aaa-rendering-techniques.md rec 1 (and rec 2 for opaque far proxies), lamp_shadows.rs | PI |
| [EA02-09](02-rendering.md) | Ray-traced shadows have no temporal denoiser, although RT1's plan had one | 2 | P1 | L | RT1 / RT5, aaa-rendering-techniques recs 3 and 4, PI-18 (shared budget) | R29 |
| [EA02-10](02-rendering.md) | TAA upscaling samples textures without a mip bias | 2 | P2 | S | G9 (stage 2), PI-4 | R29 |
| [EA02-11](02-rendering.md) | First sights still stall for 30–62 ms; progressive texture residency is not among ADR-0051's options | 2 | P2 | M | PI-7 (host screen), ADR-0051 | PI |
| [EA02-12](02-rendering.md) | The light tile array is allocated and uploaded in full every frame | 3 | P3 | S | matrix.md "Tiled (Forward+) lights" row, PI-8 (lights scene) | PI |
| [EA02-13](02-rendering.md) | GPU objects are created every frame in steady state | 3 | P3 | S | frame-thread thread (PI-16 follow-up), EA02-01 | PI |
| [EA02-14](02-rendering.md) | GPU-resident group instances, the remaining part of PI-16 | 2 | P1 | L | PI-16 (its remainder), PI-14 #1 trigger | PI |
| [EA02-15](02-rendering.md) | Oversized, mixed-concern source files in `renderer/` | 3 | P2 | M | organize skill, EA02-01 | R29 |
| [EA02-16](02-rendering.md) | The ray-traced tier relies on TAA, but no preset turns TAA on | 2 | P3 | S | RL2 / ADR-0013, aaa-rendering-techniques rec 8 | R29 |
| [EA03-1](03-editor.md) | Ten undo stacks, chosen by mouse hover; Edit menu and Undo History only know the world | 3 | P1 | M | NEW (follow-up of U20-B1, U17, CW3.1) | R24 |
| [EA03-2](03-editor.md) | Undo memory has no limit; the Model Studio snapshots whole meshes per step, and imports keep file bytes | 3 | P1 | M | NEW (PI Phase 15 editor row) | R24 |
| [EA03-3](03-editor.md) | The document tracker (CW3.1) isn't the only list. Tree Studio and Character Studio tab edits are lost with no prompt | 3 | P0 | S | CW3.1 / CF9 follow-up | R21 |
| [EA03-4](03-editor.md) | Studio documents survive closing and switching projects (suspected wrong-project save) | 3 | P1 | S | CW3.1 follow-up | R21 |
| [EA03-5](03-editor.md) | No Studio/Document abstraction; adding an editor means editing about 12 places in a 188-field god object | 3 | P1 | L | G11/L6 (`EditorContext`), CW3.1, CW3.2 | R24 |
| [EA03-6](03-editor.md) | The shortcut table is bypassed in the Character Studio, code tabs and parts of the Model Studio, so rebinding doesn't reach them | 2 | P2 | S | V16, V23 | R24 |
| [EA03-7](03-editor.md) | Nine copies of the orbit camera, with three meanings for the right mouse button | 3 | P1 | M | NEW (CP5 Object Viewer follow-up) | R24 |
| [EA03-8](03-editor.md) | Every frame redoes dirty and warning bookkeeping without checking revisions | 3 | P2 | S | PI Phase 15 ("Repainting everything each Play frame", status 2) | R24 |
| [EA03-9](03-editor.md) | Panels mutate the app while drawing, then request another frame; the Character workspace's Intent pattern isn't used elsewhere | 3 | P2 | L | G11/L6 (`EditorContext`) | R24 |
| [EA03-10](03-editor.md) | Properties picks files through blocking system dialogs; there's no in-editor asset picker | 2 | P2 | M | QA-023 follow-up | R24 |
| [EA03-11](03-editor.md) | Seven copies of "document + undo + saved" code; Behavior Tree and Dialogue are near-clones | 7 | P2 | M | NEW (V24 / Phase 91 follow-up: canvas shared, documents not) | R24 |
| [EA03-12](03-editor.md) | The Block editor re-describes all 209 block kinds in exhaustive matches; `block_editor.rs` regrew to 3,984 lines | 3 | P2 | L | CP4 (CW4.1) and Phase 6 R12 follow-up | R25 |
| [EA03-13](03-editor.md) | G11/L6 is marked "Implemented", but the core crate grew and the obvious next moves weren't made | 2 | P1 | L | G11/L6 | R24 |
| [EA03-14](03-editor.md) | Menus are written twice (header and macOS native), plus ribbon and palette tables | 3 | P3 | M | NEW (V16 spirit) | R24 |
| [EA03-15](03-editor.md) | Each studio has its own document model: tab per file, a single tab with a hidden list, single document, or follows the selection | 3 | P2 | L | CW3.2, CW2.7 follow-up | R24 |
| [EA03-16](03-editor.md) | No single "open this file" action; Ctrl+K only opens materials and data tables | 2 | P2 | S–M | CW3.2 follow-up | R24 |
| [EA03-17](03-editor.md) | Accessibility gaps: no keyboard way between panels; block and graph canvases are invisible to screen readers | 2 | P2 | M | V6, V25, V26 follow-up | R24 |
| [EA03-18](03-editor.md) | Two things are called "Character Studio" | 3 | P3 | S | NEW (route to the naming thread for wording) | R25 |
| [EA03-19](03-editor.md) | The editor's steering file is a 16 KB file map, against the repo's own rule | 3 | P2 | S | Phase 6 (#191) follow-up | R24 |
| [EA03-20](03-editor.md) | Files split in Phase 6 have regrown, and nothing warns | 6 | P3 | S | Phase 6 (#191) | R22 |
| [EA04-01](04-assets.md) | Export Package leaves out every asset referenced by `ax://` ID | 3 | P1 | S | R12 (packages, "asset migration between projects") | R21 |
| [EA04-02](04-assets.md) | Duplicate detection holds whole files in memory per size bucket | 3 | P1 | S | R12 (duplicate detection, #260) | R21 |
| [EA04-03](04-assets.md) | Licence and attribution provenance is stored where it never travels | 3 | P1 | S | 4.4 / G1 (Toolbox; "project-level attribution snapshots") | R26 |
| [EA04-04](04-assets.md) | Asset Check blocks the UI thread and reparses every model from source | 3 | P1 | M | R12 (Asset Check) and R13; Build Game's pre-check goes to the #575 thread | R26 |
| [EA04-05](04-assets.md) | Assets panel walks `assets/` and the global library on the UI thread every 2 s | 3 | P1 | M | NEW (editor perf; inform the PI thread) | R26 |
| [EA04-06](04-assets.md) | Every watched change triggers a full-project cook pass | 3 | P2 | M | L2 | R26 |
| [EA04-07](04-assets.md) | The ID index is dropped and re-read synchronously on any sidecar change | 3 | P2 | S | L2 (stable IDs) | R26 |
| [EA04-08](04-assets.md) | The cooked stamp is never refreshed after a hash match, so mtime-only changes cost a full read every time | 3 | P2 | S | L2 | R26 |
| [EA04-09](04-assets.md) | Caches are keyed by path, so rename, move and Organize recook everything moved | 2 | P2 | S | L2, R12 (Rename or Move) | R26 |
| [EA04-10](04-assets.md) | Build Game doesn't cook models; cooked models ship only when present | 2 | P1 | M | L2 / G12. Route to the #575 thread for the Build Game side | R28 |
| [EA04-11](04-assets.md) | Reference tracking misses CSS `url()`, scatter palettes and other project JSON | 2 | P2 | M | R12 (unified Phase 70 references) | R26 |
| [EA04-12](04-assets.md) | Project JSON assets (materials, prefabs, clips, state machines) have no IDs | 2 | P2 | L | L2 / R12 | R26 |
| [EA04-13](04-assets.md) | A file moved without its sidecar silently gets a new ID; orphaned sidecars aren't reported | 2 | P2 | S–M | R12 | R26 |
| [EA04-14](04-assets.md) | First-time IDs are random per machine, so two teammates can mint different IDs | 4 | P3 | S | NEW (L2 follow-up) | R26 |
| [EA04-15](04-assets.md) | No reimport or "update from source" with the settings used at import | 6 | P2 | M–L | NEW (P7 follow-up; L2) | R26 |
| [EA04-16](04-assets.md) | Case-mismatched references pass on Windows and fail on Linux | 6 | P1 | S | NEW (tell the AXP thread) | R26 |
| [EA04-17](04-assets.md) | Importer coverage gaps: vertex colours not drawn, compressed glTF refused, emissive strength ignored | 2 | P2 | M | NEW (P7 importer coverage; rendering agent for the shader side) | R26 |
| [EA04-18](04-assets.md) | Audio has no import settings; sounds are decoded whole on the host thread at first play | 6 | P2 | M | 4.5 (audio improvements); coordinate with the audio specialist | R26 |
| [EA04-19](04-assets.md) | Thumbnails: no disk cache, full-resolution decodes every session, no model thumbnails | 2 | P2 | M | NEW (Assets panel) | R26 |
| [EA04-20](04-assets.md) | Mips are box-filtered in gamma space; normal-map mips are not renormalized | 3 | P3 | S | L2 (and RP texture quality) | R26 |
| [EA04-21](04-assets.md) | CPU asset caches never evict | 6 | P2 | M | PI thread (memory; G7 memory breakdown) | PI |
| [EA04-22](04-assets.md) | No large-project benchmark for the asset pipeline | 6 | P1 | S–M | PI-8 (stress scenes) and PI baselines | PI |
| [EA04-23](04-assets.md) | No project-defined content validation rules | 2 | P3 | M | R12 ("Asset validation", "Mesh optimization profiles") | R26 |
| [EA04-24](04-assets.md) | No "what does this asset use" view (dependencies), only "who uses it" | 2 | P3 | S | R12 ("asset dependency tracking") | R26 |
| [EA04-25](04-assets.md) | Build packaging ships all of `assets/` and model sources (route to #575) | 2 | P2 | M | G12 / M9 / R13. Route to the #575 thread | R28 |
| [EA05-01](05-runtime.md) | The dedicated server steps no NPCs, Humanoid MoveTo or animation | 3 | P1 | M | NEW (multiplayer readiness; ADR-0029, G14 follow-up) · Compares: Roblox runs Humanoids, Pathfind | R23 |
| [EA05-02](05-runtime.md) | Perception and Chase Player see only the first Player | 3 | P1 | M | NEW (follows EA05-01) · Compares: Unreal AIPerception senses any registered stimulus source. Rob | R23 |
| [EA05-03](05-runtime.md) | Third-person camera has no collision (passes through walls) | 6 | P1 | S | NEW · Compares: Roblox Popper camera, Unreal `USpringArmComponent` probe, Unity Cinemachine Deoc | R27 |
| [EA05-04](05-runtime.md) | No look sensitivity, invert-Y or stick speed settings | 6 | P2 | S | NEW (UserGameSettings / accessibility) · Compares: Roblox `UserGameSettings.MouseSensitivity`; s | R27 |
| [EA05-05](05-runtime.md) | Characters can't push dynamic bodies or ride moving physics bodies | 3 | P2 | M | ADR-0007 follow-up · Compares: Roblox Humanoid pushes physically; Unreal CharacterMovement has ` | R27 |
| [EA05-06](05-runtime.md) | Root motion bypasses the controller: no collision, client-only | 3 | P2 | M | Phase 39 root motion, MM4 D3 · Compares: Unreal CharacterMovement consumes root motion through i | R27 |
| [EA05-07](05-runtime.md) | The server has no posed skeletons: no bone-accurate hitboxes or server animation events | 6 | P2 | L | NEW (pairs with EA05-01; Phase 81 lag compensation) · Compares: Roblox R15 animates Motor6D limb | R23 |
| [EA05-08](05-runtime.md) | Navmesh has one hard-coded profile, no agent radius, no links, no avoidance | 2 | P2 | L | NEW (nav; I7/M13 follow-ups) · Compares: Roblox `CreatePath{AgentRadius, AgentHeight, AgentCanJu | R27 |
| [EA05-09](05-runtime.md) | Scripts can't ask for a path (no PathfindingService equivalent) | 6 | P1 | M | NEW (naming thread for the alias; L7 GameSystem pattern) · Compares: Roblox PathfindingService;  | R27 |
| [EA05-10](05-runtime.md) | Behavior trees can't be extended: 9 node kinds, no Lua leaf, no blackboard | 2 | P2 | M | NEW (Phase 16 follow-up) · Compares: Unreal BT tasks, decorators and Blackboard; Unity Behavior  | R27 |
| [EA05-11](05-runtime.md) | Two separate NPC movement systems: NavigationAgent and Humanoid MoveTo | 3 | P2 | M | M13 (shared mesh) follow-up · Compares: Unity NavMeshAgent with `updatePosition=false` driving a | R27 |
| [EA05-12](05-runtime.md) | Body animation has no LOD or update-rate reduction | 2 | P2 | M | PI-13 / PI matrix "Skeletal LODs" row, F7 pattern · Compares: Unreal Update Rate Optimization; U | PI |
| [EA05-13](05-runtime.md) | Audio decodes every sound fully on the frame thread; no voice limit | 2 | P2 | M | M5 (threaded loading, PreloadAsync) and G7 (memory) follow-up · Compares: Unity's `AudioClip` lo | R26 |
| [EA05-14](05-runtime.md) | Host glue duplicated between the player and editor Play | 7 | P3 | S | M1 follow-up · Compares: — | R27 |
| [EA05-15](05-runtime.md) | Runtime UI lays everything out again every frame | 2 | P2 | L | M14 follow-up · Compares: Unity UI Toolkit and UMG retain layout and invalidate on change | R27 |
| [EA05-16](05-runtime.md) | Oversized runtime files: `animators.rs`, `weather.rs`, `character/lib.rs` | 3 | P3 | S–M | organize skill / NEW · Compares: — | R27 |
| [EA05-17](05-runtime.md) | GameSystem (L7) doesn't register frame steps; `sim` hard-wires gameplay calls | 2 | P3 | M | L7 · Compares: Unity's PlayerLoop insertion; Unreal tick groups | R25 |
| [EA05-18](05-runtime.md) | Generated foliage relies on cross-machine identical `sin`/`cos` | 4 | P2 | S | PW1 / ADR-0014 · Compares: — | R27 |
| [EA05-19](05-runtime.md) | No swimming, buoyancy or water volumes for gameplay | 6 | P2 | L | NEW (LE4 water follow-up) · Compares: Roblox terrain water with swimming and buoyancy; Unreal Wa | R27 |
| [EA05-20](05-runtime.md) | Vendored rapier patch not upstreamed | 2 | P3 | S | NEW · Compares: — | R27 |
| [EA05-21](05-runtime.md) | Motion-matching search on the frame thread, in lockstep | 4 | P3 | S–M | MM4 · Compares: Unreal Pose Search runs on worker threads | PI |
| [EA05-22](05-runtime.md) | Gamepad backend (gilrs) lives in the `ui` crate; no haptics | 3 | P3 | S | AXP thread (input backends); naming thread for the alias · Compares: Unity Input System haptics; | R27 |
| [EA05-23](05-runtime.md) | Terrain ground has no per-material physical properties | 2 | P3 | M | Phase 34 materials · Compares: Roblox terrain materials carry physical properties | R27 |
| [EA06-01](06-scripting.md) | Method, value-type and library declarations live apart from their implementations, checked one way only | 3 | P2 | L | NEW (sits on L7's `GameSystem`) | R25 |
| [EA06-02](06-scripting.md) | Global, keyword and service lists are copied by hand and have drifted | 3 | P2 | M | NEW; naming thread (alias machinery, PR 3 in `docs/research/naming.md:57`) | R25 |
| [EA06-03](06-scripting.md) | `game.PhysicsService` fails although `game:GetService("PhysicsService")` works | 3 | P2 | S | NEW | R21 |
| [EA06-04](06-scripting.md) | Definitions lack the class hierarchy and typed lookups that the runtime and in-editor completion already know | 2 | P2 | M | G4 | R25 |
| [EA06-05](06-scripting.md) | Events are untyped: `Signal` has no payload types | 2 | P2 | M | G4 | R25 |
| [EA06-06](06-scripting.md) | The in-editor checker and the VS Code set-up use different luau-lsp platforms; the code comment says otherwise | 3 | P2 | S | G4 | R25 |
| [EA06-07](06-scripting.md) | Plugin and test-spec files are checked as game scripts; spec globals have no types at all | 2 | P2 | S–M | G4, G10, Phase 53 | R25 |
| [EA06-08](06-scripting.md) | The plugin API's types are a third hand-kept copy, checked by scraping source text, and absent from the API Reference | 3 | P2 | M | G10 | R25 |
| [EA06-09](06-scripting.md) | Plugins can't run editor commands or reach the script editor beyond `OpenScript` | 6 | P2 | M | G10 | R25 |
| [EA06-10](06-scripting.md) | Project plugins still start with no opt-in trust (REM-P0-05 unchanged at 6044416) | 3 | P0 | M | REM-P0-05 (route to whoever owns security; this audit adds nothing beyond confirming it) | R21 |
| [EA06-11](06-scripting.md) | Editor Play always installs the debugger: every Luau instruction calls the step hook, and `--!native` never runs in the editor | 3 | P1 | M | REM-P0-11 (adds the native-code part and a lazy-install design); PI matrix "Scripting" row | R21 |
| [EA06-12](06-scripting.md) | No Luau memory cap, and editor Play runs in the editor's process | 6 | P1 | S | REC-P3-02 | R21 |
| [EA06-13](06-scripting.md) | Each block kind is described in about 11 per-kind matches across 7 production files | 3 | P2 | L | NEW (organize pass) | R25 |
| [EA06-14](06-scripting.md) | The UI Event Graph has a second node catalogue and Lua emitter that overlap the block translator | 3 | P2 | M | NEW (coordinate with the naming thread) | R25 |
| [EA06-15](06-scripting.md) | Completion is a separate hand-written type follower; luau-lsp is used only through cold `analyze` runs | 2 | P2 | L | G4 | R25 |
| [EA06-16](06-scripting.md) | Script lifecycle and API completeness gaps: no `Enabled` on scripts, no `warn` | 6 | P2 | S–M | NEW | R25 |
| [EA06-17](06-scripting.md) | Property descriptions are repeated per concrete class (29% duplicates) | 3 | P3 | M | NEW | R25 |
| [EA06-18](06-scripting.md) | Behavior-tree and dialogue node kinds are defined twice, and the ADR says they compile to Lua | 3 | P3 | S | NEW | R25 |
| [EA06-19](06-scripting.md) | No formatter | 6 | P3 | M | G4 | R25 |
| [EA07-1](07-networking.md) | Player identity is self-asserted, so saves and the admin console can be taken over | 3 | P0 | M | SEC-003 / REM-P0-06 (still open at 6044416), C12 identity seam | R21 |
| [EA07-2](07-networking.md) | Multiplayer player data is silently wiped by a non-finite number or a damaged file | 3 | P0 | S | BUG-001 / REM-P0-12 (partly fixed) | R21 |
| [EA07-3](07-networking.md) | Two servers of one game on one machine share player files; `--data` moves only the certificate | 3 | P1 | S | NEW (pairs with O2) | R21 |
| [EA07-4](07-networking.md) | A client can claim any empty seat in the world, including a VehicleSeat, and so take its vehicle | 3 | P1 | S | MP3b follow-up | R21 |
| [EA07-5](07-networking.md) | RemoteFunction calls the server can't answer pile up without bound, and `InvokeClient` never times out | 3 | P1 | S | MP3 follow-up | R21 |
| [EA07-6](07-networking.md) | Two secure-connection gaps: unsecured fallback sends the password in plaintext, and the password check runs before the rate limit | 3 | P1 | S | SEC-004 / REM-P0-07 and SEC-011 / REM-P1-04 (both still open at 6044416) | R21 |
| [EA07-7](07-networking.md) | The join `Hello` has no size or content bounds | 3 | P2 | S | MP3 follow-up | R21 |
| [EA07-8](07-networking.md) | The relay's UDP loop blocks on host TCP writes, writes race each other, spoofed Binds amplify through hosts, and host threads are uncapped | 3 | P1 | M | SEC-009 / BUG-002 / REM-P0-13 / REM-P1-01 (still open) | R21 |
| [EA07-9](07-networking.md) | LAN discovery is always on, answers any source address, and amplifies about 10× | 3 | P2 | S | NEW | R21 |
| [EA07-10](07-networking.md) | Proven on one machine, not across real networks, and emulation exists only on the loopback | 4 | P1 | M | MP7, G13, SH hand checks, MP6a hand check | R23 |
| [EA07-11](07-networking.md) | The Steam backend is unverified against Valve's real library | 4 | P1 | S | SH2–SH5 hand checks | R23 |
| [EA07-12](07-networking.md) | The dedicated server is not operable as a service: no graceful SIGTERM, health check, structured logs or admin console | 5 | P1 | M | R19 O2, BUG-004 / REM-P1-03, REC-P2-05 | R23 |
| [EA07-13](07-networking.md) | Server, relay and collab-server binaries aren't shipped, and Build Game has no server target | 6 | P1 | M | O2 + Game build/export thread | R23 |
| [EA07-14](07-networking.md) | The join snapshot is one reliable message under a 5 MiB channel cap | 3 | P2 | M | NEW (adjacent to PI-7 / PI-12; perf thread owns cost) | R23 |
| [EA07-15](07-networking.md) | Persistence is a local file per server, with no store shared across servers, no session lock and no history | 2 | P2 | M | R19 (O3/O8 seam), NEW | R23 |
| [EA07-16](07-networking.md) | The Collaborate client still writes host-supplied paths without checking them | 3 | P0 | S | SEC-001 / REM-P0-04 (still open at 6044416) | R21 |
| [EA07-17](07-networking.md) | No written, versioned protocol specs for third-party hosting | 6 | P2 | S | R19 §5 (one versioned API), MP5 | R23 |
| [EA07-18](07-networking.md) | Reuse `axcenity-relay` for Collaborate across NAT, rather than a separate website relay | 5 | P2 | M | R19 O4, MP5a | R23 |
| [EA07-19](07-networking.md) | `Network` is a god object | 3 | P2 | M | NEW (organize skill) | R23 |
| [EA07-20](07-networking.md) | Prediction covers only characters; owned assemblies and projectiles still trust the client | 5 | P2 | XL | MP6b | R23 |
| [EA07-21](07-networking.md) | No per-player visibility beyond distance streaming | 6 | P3 | M | NEW | R23 |
| [EA07-22](07-networking.md) | Per-peer serialization of the same Update (route to perf) | 3 | P2 | S | PERF-004 / REC-P1-02 → route to the Performance initiative thread (PI-12) | PI |
| [EA07-23](07-networking.md) | IPv4 only | 6 | P2 | M | MP5b follow-up | R23 |
| [EA07-24](07-networking.md) | Fixed 0.1 s interpolation delay | 2 | P3 | S | NEW | R23 |
| [EA08-1](08-perf-testing.md) | The regression gate has baselines for only 8 of 42 runs on the owner's current machine | 2 | P1 | S | PI-2/PI-2b (regression detection), PI-8 (stress scenes are not in `runs` either) | PI |
| [EA08-2](08-perf-testing.md) | The gate judges medians only | 2 | P1 | M | PI-2b, PI-7 (worst-frame priority) | PI |
| [EA08-3](08-perf-testing.md) | 345 GPU tests pass silently when no adapter is found | 3 | P1 | S | NEW (QA audit follow-up; related to deferred M10) | R22 |
| [EA08-4](08-perf-testing.md) | Only local runs verify anything, yet `main` goes red unnoticed and releases run no tests | 3 | P1 | S–M | QA-025/028/029 follow-up; M10 (deferred) within the policy's release-tag scope. Paul decides (b) | R22 |
| [EA08-5](08-perf-testing.md) | The local CI equivalent has drifted from `ci.yml` | 2 | P2 | S | NEW (ADR-0011 / ADR-0018 tooling) | R22 |
| [EA08-6](08-perf-testing.md) | Three classes of flaky test | 4 | P2 | M | QA-025/028/029 follow-up | R22 |
| [EA08-7](08-perf-testing.md) | Crash reporting covers the player only, with no backtrace; the editor and server have none | 2 | P1 | M | NEW; it is the local prerequisite of competitive roadmap 7.5 "Crash reporting" (R19) | R22 |
| [EA08-8](08-perf-testing.md) | Error handling in the runtime crates is disciplined | 1 | P3 | S | NEW | — |
| [EA08-9](08-perf-testing.md) | Test coverage is never measured, and some crates are thinly tested | 6 | P2 | S | NEW | R22 |
| [EA08-10](08-perf-testing.md) | `net`'s message decoders get no randomized input | 2 | P2 | S | NEW (route to the networking specialist; M11/MP3 area) | R22 |
| [EA08-11](08-perf-testing.md) | Editor responsiveness and startup are outside the gate | 2 | P2 | M | PI-2 (editor side), PI-15 for the desktop runs | PI |
| [EA08-12](08-perf-testing.md) | Tracy instrumentation is too sparse to explain hitches | 2 | P2 | S | PI-0 matrix row "Worker-thread utilization" (`matrix.md:20`) | PI |
| [EA08-13](08-perf-testing.md) | The representative scenes are private and partly ungated | 2 | P2 | M | PI-8 (stress scenes), PI-15 | PI |
| [EA08-14](08-perf-testing.md) | Performance and pacing are validated on one OS and one GPU vendor | 4 | P1 | M | AXP thread (AXP1+), PI-15 | PI |
| [EA08-15](08-perf-testing.md) | The public performance claims are stale | 2 | P2 | S | PI-15 (re-runs), docs | PI |
| [EA08-16](08-perf-testing.md) | 97 ignored micro-benchmarks print text and are not tracked | 2 | P3 | M | PI-2b | PI |
| [EA08-17](08-perf-testing.md) | Golden-image coverage is thin and its metric is coarse | 2 | P2 | M | NEW (route to the rendering thread) | R22 |
| [EA08-18](08-perf-testing.md) | A missing audio device turns every Play into errors | 3 | P2 | S | QA follow-up | R22 |
| [EA08-19](08-perf-testing.md) | The shipped `dist` profile is never benchmarked | 4 | P3 | S | PI-2 | PI |
| [EA08-20](08-perf-testing.md) | The doc-test step runs zero doc tests | 7 | P3 | S | NEW | R22 |
| [EA09-01](09-competitive.md) | The Learn page's samples are missing from every installed editor | 3 | P1 | S–M | C8 (docs and starter games); guides thread (doc text); release packaging | R28 |
| [EA09-02](09-competitive.md) | No community contribution or security workflow | 6 | P1 | S | NEW | R22 |
| [EA09-03](09-competitive.md) | Three repository identities across code and docs, including the updater | 3 | P1 | S | release-system; naming thread for wording | R22 |
| [EA09-04](09-competitive.md) | User-facing docs are split, and the HTML guides are orphaned | 3 | P2 | M | C8; guides thread | R28 |
| [EA09-05](09-competitive.md) | No end-to-end beginner track, and tutorials don't track progress | 2 | P1 | M | C8; guides thread; EA09-01 | R28 |
| [EA09-06](09-competitive.md) | Built games lack basic shipping polish | 2 | P2 | M | R13; Build Game thread (#575 follow-ups) | R28 |
| [EA09-07](09-competitive.md) | No store upload step (Steam, itch.io) | 6 | P2 | M | R19 §4.3 ("leaving a folder to zip for itch.io or Steam"); Build Game thread; SH5 | R28 |
| [EA09-08](09-competitive.md) | Game update manifest (R19 O1) not built | 5 | P2 | L | R19 O1 | R28 |
| [EA09-09](09-competitive.md) | Steam layer stops at networking | 6 | P2 | M | SH (ADR-0054); Paul's decision per player-hosted-multiplayer §4 | R28 |
| [EA09-10](09-competitive.md) | Internet multiplayer without Steam needs a self-hosted relay | 5 | P2 | M | R19 (hosting stage A); MP5; ADR-0026 | R28 |
| [EA09-11](09-competitive.md) | No way to debug or profile a built game | 6 | P2 | L | G6, G7, R13 | R28 |
| [EA09-12](09-competitive.md) | External editors get types but no debugger or "open in editor" | 2 | P3 | S | C3, G4, G6 | R28 |
| [EA09-13](09-competitive.md) | Extend the MCP lead instead of building a hosted assistant | 1 | P2 | M | `docs/research/mcp` (D6, D7); keeps §9's deferral | R28 |
| [EA09-14](09-competitive.md) | Asset and plugin ecosystem is thin, and the bar moved | 2 | P2 | M | G1, G10, R19 O6 | R28 |
| [EA09-15](09-competitive.md) | Unsigned editor installers greet every new user with OS warnings | 5 | P2 | S | release-system D7 follow-up | R28 |
| [EA09-16](09-competitive.md) | The editor is English-only | 6 | P3 | L | NEW | R28 |
| [EA09-17](09-competitive.md) | Smallest shipped game is 136.5 MB, and builds ship every asset | 3 | P2 | M | QA-024 follow-up; G12; R13 | R28 |
| [EA09-18](09-competitive.md) | Competitive documents are stale on main | 3 | P2 | S | roadmap §11 maintenance rule | R28 |
