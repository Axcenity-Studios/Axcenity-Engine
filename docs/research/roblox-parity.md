# Roblox parity assessment

Paul's request of 2026-12-06: where Axcenity stands against Roblox Studio and the Roblox engine in sixteen areas, what is missing, in which order to build it, the risks, and the acceptance tests. Assessment only: nothing here is built yet.

- **Base:** `main` at `c0b8493` (2026-12-06, after #798).
- **Roblox reference:** the Engine API index (646 classes, fetched 2026-11-28), the Studio overview, [server authority](https://create.roblox.com/docs/projects/server-authority) (full release 2026), the [Input Action System](https://create.roblox.com/docs/input/input-action-system), and the [RDC 2026 announcements](https://about.roblox.com/newsroom/2026/09/rdc-2026-the-world-needs-more-play) (orthographic camera and sprites, "Roblox Everywhere" standalone apps, web play, offline play, Scene Generator). Roblox facts are **claimed** from its docs; no Roblox build was run.
- **Builds on, doesn't repeat:** the AE program's inventory ([feature-expansion/inventory.md](feature-expansion/inventory.md), 2026-12-02), the engineering audit ([engineering-audit/](engineering-audit/README.md), EA IDs), the physics program ([advanced-physics/](advanced-physics/README.md), AP1–AP9), cross-platform ([cross-platform-expansion/](cross-platform-expansion/README.md), AXP), Shield, R19 online services, and the [naming](naming.md) rules. Every gap below names the plan that already owns it. A gap no plan owns gets a new **RP** ID.

## Method and status words

For each capability: found the class, service or tool; found the tests that exercise its behaviour (not only its existence); checked the topic doc and the wiki for hand checks on real machines. The cloud run on this commit (section 6) re-ran the gameplay-side crates.

| Status | Meaning |
|---|---|
| **Surpasses** | Does what Roblox does and more, tested |
| **Meets** | Equivalent for a developer, tested |
| **Partial** | Some of it works and is tested; named parts are missing |
| **Missing** | Nothing a developer can use |
| **Unverified** | Built and unit-tested, but the condition that matters (two real computers, a real device, a real store) has never been run |
| **N/A** | Roblox platform feature that Axcenity's open, self-hosted model replaces or rules out |

Names follow Axcenity's own API (Roblox names only to identify the comparison).

## 1. Existing strengths

Where Axcenity already beats Roblox, with the evidence that it works:

1. **Rendering.** Physically based sky and atmosphere, volumetric fog, clouds, weather and seasons with snow that piles and deforms, GPU grass, optional hardware ray tracing (shadows, AO, reflections, GI), light and reflection probes, SSGI, TAA and FSR upscaling, clear coat, parallax and detail maps, bokeh. `render` has ~700 tests, and baselines are measured against Unity and Unreal ([performance-initiative](performance-initiative/README.md)). Roblox's Future lighting is far behind this.
2. **Animation.** State machines, blend spaces, inertialization, motion matching, retargeting with profiles, a curve editor, IK, foot placement, facial controls with lip sync, a Sequencer and movie rendering (`anim` ~240 tests). Roblox's Animation Graphs (released July 2026) cover the state machine and blend part only.
3. **Destruction.** Pre-fractured and progressive destruction with connection graphs, replicated (AP3). Roblox has no fracture, only `Explosion` breaking joints.
4. **Character movement.** Acceleration, air control, coyote time, jump buffer, multi-jump, ladders, wall climb, mantle, vault, ledge grab, wall jump and slope slide (AP2), with client prediction (MP6a). Roblox needs scripts or community modules for most of these.
5. **Ownership.** Apache-2.0, no royalty, standalone builds for Windows, macOS and Linux, signed builds (Shield), and self-hosted dedicated servers (rooms, an RCON console, a Pterodactyl/Pelican egg, a relay, Steam P2P). Roblox games can't leave Roblox.
6. **Files and version control.** Whole projects are plain-text files in Git. Prefabs are linked copies with per-copy overrides, nesting and variants, and `.axpkg` packages bring their dependencies. Roblox's Script Sync syncs only scripts.
7. **Security.** Axcenity Shield checks movement, hits and the economy, with bans, an audit trail, signed content and a fuzzed wire (`shield` ~180 tests). Roblox's server-authoritative model reached full release only in 2026.
8. **Editor breadth.** Model Studio (sculpting, LODs, collision), Character Studio, Tree Studio, Terrain Studio, the UI Designer with CSS and a component kit, Blocks that convert to and from Lua, a node graph, data tables, a dialogue and quest graph, a Team Board, the Performance Advisor, Asset Check and a script profiler.
9. **AI connection.** MCP with 42 tools, headless or in the editor, with profiles, token budgets, confirmation for destructive changes and a checkpoint before each AI session. It works with any client, including local models.
10. **Tests as a workflow.** Game tests can simulate input (`Test.press/click/type`) and write JUnit (`axcenity-test`). The templates ship tests.
11. **Gameplay systems Roblox leaves to scripts.** Abilities and effects with stacking, stats, factions, conditions, server-held items with containers, equipment, drop and pickup (AE-01.1–01.2), quests and dialogue, behaviour trees and perception.

## 2. Confirmed missing or incomplete

Only real gaps. "Owner" names the existing plan, so nothing is planned twice.

| ID | Gap | Area | Status | Owner |
|---|---|---|---|---|
| RP-01 | Game multiplayer has never run between two real computers. A dedicated server ran on the test VM's panel; no client has played over a real link at scale | Multiplayer | Unverified | G13 / MP7 / AE-10.1 |
| RP-02 | Persistent data is local files of scalar values per server. `SetPlayerData` takes no tables, there is no atomic update or session lock, no shared store across servers, and no ordered store for leaderboards | Persistent data | Partial | EA07-15, AE-11.2 (new seam: RP-02) |
| RP-03 | No cross-server messaging, presence or shared memory store (Roblox: MessagingService, MemoryStoreService) | Cross-server | Missing | AE-11.4 |
| RP-04 | Room transfers and redirects exist (`TransferRoom`, `Redirect`), but only from the server console. Scripts can't send a player to another room or server with data (Roblox: TeleportService) | Cross-server | Partial | New |
| RP-05 | No server-side HTTP requests for scripts. `HttpService` only does JSON and GUIDs. Self-hosted games need webhooks and their own back ends | Services | Missing | New |
| RP-06 | No unreliable NetworkEvent for scripts. The transport has an unreliable channel, but scripts can't use it | Replication | Missing | New |
| RP-07 | Prediction covers characters only (MP6a). Physics bodies near the player and server-run vehicles aren't predicted or rolled back, which Roblox's server authority does | Replication | Partial | MP6b/MP6c (Paul's call) |
| RP-08 | Parallel Luau: `task.desynchronize` and `ConnectParallel` exist only as no-ops (`script/src/task.rs`), and there are no Actors | Scripting | Missing | New |
| RP-09 | No runtime mesh or image editing from scripts (Roblox: EditableMesh, EditableImage). The `mesh_edit` crate exists only in the editor | Scripting / rendering | Missing | New |
| RP-10 | World-space and 3D-in-UI: no UI on a part's face (SurfaceGui), and no 3D view inside UI (ViewportFrame) | UI | Missing | New |
| RP-11 | No beams, trails, or a per-object highlight. OutlineEffect is screen-wide | Rendering / VFX | Missing | New (R17 follow-up) |
| RP-12 | No drag interaction: dragging 3D objects (DragDetector) or UI (UIDragDetector) | Interaction | Missing | New |
| RP-13 | Navigation: one agent profile on a 4-way grid, with no agent radius, area costs or modifiers, no jump or climb links, and no crowd avoidance | AI | Partial | EA05-08, EA05-11, AE-02.3/02.4 |
| RP-14 | Behaviour trees: no Lua leaf, no typed blackboard, ticked every frame | AI | Partial | EA05-10, AE-02.1 |
| RP-15 | Audio: whole sounds decoded on the frame thread, no voice limit, no analyzer or routing graph; no voice chat; no text-to-speech | Audio | Partial | EA04-18, EA05-13, AE-04 (voice chat: new) |
| RP-16 | Missing constraints: universal, plane, no-collision pair, rigid, torsion spring, line force, sliding ball. Force volumes, aerodynamics, drivetrains, soft ropes and cloth Instances, active ragdolls | Physics | Partial | RP-16 (constraints); AP4–AP7 (rest) |
| RP-17 | No `Explosion`: blast impulse, damage falloff and joint breaking tied to AP3. Today it is a particle preset only | Physics / gameplay | Missing | New (uses AP3, AE-01.4) |
| RP-18 | Terrain is a heightfield with holes and mesh pieces. Caves and overhangs wait on the PW8 voxel benchmark, and there is no region read or write API like ReadVoxels | Terrain | Partial | PW8 |
| RP-19 | Mobile and VR: designed (AXP2–AXP6), not built. No touch thumbstick, no haptics (EA05-22), no device emulator in the editor | Platforms | Missing | AXP, AE-08.4 |
| RP-20 | Built games and live servers can't be profiled or debugged. Only Play in the editor has the debugger and profiler | Debugging | Partial | EA09 (R28), AE-06 |
| RP-21 | Publishing stops at a folder and a zip: no installers, no update delivery (R19 O1), no Steam or itch upload, and no server build target | Publishing | Partial | EA09-06/07/08, EA07-13, AE-12 |
| RP-22 | Learn's samples are missing from installed editors, and there is no end-to-end beginner track | Onboarding | Partial | EA09-01, EA09-05 |
| RP-23 | Asset discovery: the Depot reads ambientCG, Poly Haven and Openverse, but there are no community uploads and no plugin index (Roblox: Creator Store) | Assets | Partial | AE-13.5, R19 |
| RP-24 | Avatar setup for any imported character: no automatic rigging or caging. Clothing fitting works on Axcenity's own bodies (ADR-0035) | Characters | Partial | Character Studio follow-up |
| RP-25 | Localization: no fallback chains, plurals, formatting or translation tools (Roblox: automatic text capture and translation) | UI | Partial | AE-03 |
| RP-26 | Web play (Roblox now runs in Chrome) | Platforms | Missing | AE-16 (after AXP3) |
| RP-27 | Orthographic camera and sprites (Roblox RDC26) | Rendering | Missing | AE-05, AE-15 |

**Not gaps:** Roblox's monetization (Robux, game passes, Developer Products), badges, friends and groups, avatar marketplace, moderation and mandatory text filtering, discovery, and Roblox-hosted global autoscaling. These are **N/A** for the platform. Axcenity's answers are Steam (achievements EA09-09), the chat filter hook (`OnIncomingMessage`), and self-hosting recipes (AE-11.5). Consoles are **N/A for this repository**: console SDKs are under NDA and can't live in an Apache-2.0 public repo. A private port layer is the only route, and it is Paul's business decision.

## 3. Prioritized implementation order

Ranked by: correctness before features (Paul's rule), how many games each unblocks, what depends on it, beginner reach, multiplayer safety, then cost. Sizes: **S** one PR, **M** 2–4, **L** 5–10. Items owned elsewhere keep their owner's ID; this list only sets their order against the new ones.

### Tier 1: prove what exists (correctness first)

| # | Item | Size | Why first |
|---|---|---|---|
| 1 | **RP-01** two-computer run (Fedora PC and Mac, then the test VM over the internet; bots to 32) | M + hardware | Every multiplayer claim below depends on it. Needs only Paul's machines |
| 2 | **RP-22** Learn samples in installed editors (EA09-01) | S–M | Beginners hit it on the first launch; it's the cheapest beginner win |
| 3 | **RP-06** unreliable NetworkEvent | S | Small; makes per-frame effects cheap before games depend on reliable spam |

### Tier 2: the multiplayer back end a self-hosted game needs

| # | Item | Size | Why |
|---|---|---|---|
| 4 | **RP-02** persistence seam: a `DataStore`-style API (tables up to a size cap, `Update` with retries, session locks, versions, ordered stores), with **SQLite by default** and an optional Postgres or HTTP back end | L | Every persistent game needs it. It is the base for RP-03 and AE-11 |
| 5 | **RP-04** scriptable transfers: `TeleportService`-style `MoveToRoom(player, room, data)` and `SendToServer(player, link, data)` over the existing `TransferRoom` and `Redirect` | S–M | The machinery is built and tested; only the script surface is missing |
| 6 | **RP-03** cross-server messages, presence and a shared memory store, served by the server's own hub process (no cloud needed) | M–L | Needs RP-02's back end; makes lobbies, parties and global events possible |
| 7 | **RP-05** server-only HTTP requests with a project allowlist, timeouts and size caps (Shield logs them) | S–M | Webhooks and the developer's own services; needs a security review |

### Tier 3: everyday creator features Roblox developers expect

| # | Item | Size | Why |
|---|---|---|---|
| 8 | **RP-10** SurfaceGui and ViewportFrame equivalents on the existing UI and render paths | M | Shops, signs, item previews and minimaps. The UI already lays out and draws; this is a new target |
| 9 | **RP-11** beams, trails and a per-object highlight | M | Used constantly: lasers, sword swings, selection |
| 10 | **RP-12** drag interaction for 3D objects and UI | M | Puzzles, building games, inventory UI (with AE-01.2's ItemGrid) |
| 11 | **RP-17** `Explosion` on AP3 destruction and AE-01.4 damage | S–M | Ties existing systems together; a beginner favourite |
| 12 | **RP-16** the seven missing constraints | M | Completes Roblox's constraint set; rapier has the joints |
| 13 | **RP-13 / RP-14** navigation profiles, links and avoidance; Lua leaf and blackboard | L | NPC games. Owned by EA05-08/10/11 and AE-02 |

### Tier 4: performance and reach

| # | Item | Size | Why |
|---|---|---|---|
| 14 | **RP-08** parallel Luau with Actors: separate Luau states on worker threads, read-only world access while parallel, writes when synchronized | L | Big worlds and many NPCs. It is risky (section 4), so it goes after the cheaper wins |
| 15 | **RP-15** audio streaming and voice limits (EA04-18, EA05-13), then the routing graph (AE-04) | M | Correctness and memory first, then features |
| 16 | **RP-20** remote profiling of built games and servers (the profiler stream over an authenticated port) | M | Needed before RP-01's scale numbers can be explained |
| 17 | **RP-21** installers, update manifests (O1), Steam and itch upload, and a server build target | L | Shipping. Owned by AE-12 and R28 |
| 18 | **RP-09** runtime editable mesh and image | M–L | Procedural games and painting tools. Reuses `mesh_edit` |
| 19 | **RP-07** prediction for physics bodies and vehicles (MP6b/MP6c) | L | Competitive games. Paul's call, after RP-01's numbers |

### Tier 5: platforms and the long tail

**RP-19** mobile, then VR (AXP2–AXP6 in their own order); **RP-27** orthographic camera and sprites (AE-05, AE-15); **RP-26** web (AE-16); **RP-18** volumetric terrain (PW8 benchmark first); **RP-24** avatar auto-setup; **RP-25** localization tooling (AE-03); **RP-23** community asset index (AE-13.5); voice chat (opt-in, Opus over the existing transport, after RP-01).

### Where to exceed Roblox instead of copying it

- **Persistence you can read.** RP-02 stores data as plain rows the developer can query, back up, migrate and export (GDPR deletion included), not an opaque key-value service with request budgets.
- **Teleports without a platform.** RP-04 and RP-03 work across any servers that trust the same Shield signing key. A studio's own fleet, a friend's PC and a Pterodactyl panel are all the same thing.
- **Parallel scripts that are safe by construction.** RP-08 uses typed message passing between Actors and read-only snapshots. Roblox's Actors leave races to the developer.
- **Highlights and beams in the lit world.** RP-11 uses the renderer's TAA, bloom and ray tracing, so lasers light the scene and appear in reflections.
- **Tests at every layer.** Each new service ships with an `axcenity-test` sample game that runs headless, so agents and contributors can check it without the editor.
- **Offline first.** Roblox announced offline solo play for mid-2027. Every Axcenity game already works offline, so keep it that way: no RP item may require a network service.

## 4. Dependencies and significant technical risks

**Dependencies**

- RP-01 comes before RP-07, before any MaxPlayers default change, and before AE-10's capacity claims.
- RP-02 → RP-03 → AE-11.3 (matchmaking). RP-04's data hand-off uses RP-02's record format.
- RP-17 needs AP3 (merged) and AE-01.4 damage types (not built). Build the impulse and joint breaking first, and add damage when AE-01.4 lands.
- RP-12's UI half shares hit testing with AE-01.2's ItemGrid. RP-10 needs the renderer's off-screen targets (Render Movie and probes already make them).
- RP-13 and RP-14 coordinate with AP2 for jump and climb links, and with EA05-11's merging of NavigationAgent and `Humanoid:MoveTo`.
- RP-19 is gated by AXP approvals. RP-26 needs Luau on WebAssembly (AE-16's first question) and a non-UDP transport.
- Every new class goes through ADR-0059's schema (`core::schema`), generated declarations (AE-00.3), [naming](naming.md) and `PROTOCOL_VERSION` with a `releases/` entry.

**Risks**

| Risk | Where | Mitigation |
|---|---|---|
| Parallel Luau touches the one-runtime rule (ADR-0004), the scheduler, the watchdog and memory caps. Luau isn't thread-safe per state | RP-08 | One Luau state per Actor; no shared tables; a write-intent queue applied at sync points; an ADR before code; benchmark the gain on S10k first and stop if it's under 1.5× on 8 cores |
| A shared database turns servers into a distributed system: lost updates, duplicated items, split-brain locks | RP-02, RP-03 | Version-checked `Update`, leases with expiry, and item conservation tests (AE-01.2 already has them) run against two server processes |
| Server HTTP is an SSRF and exfiltration path | RP-05 | Server-only, an allowlist in project settings, private address ranges refused, response caps, and a Shield audit log; a security-hunt pass before merge |
| Single-machine networking hides real-link problems (MTU, NAT, jitter, bandwidth) | RP-01 | Real two-machine and internet runs with `--emulate` profiles cross-checked; numbers recorded in MP7 |
| Physics prediction (RP-07) multiplies the server's motion cost, already as costly as physics with 8 players (advanced-physics §5) | RP-07 | Predict only near the local player; measure the send cost first |
| SurfaceGui and ViewportFrame add render targets per object and may blow the VRAM budget (ADR-0051) | RP-10 | A pooled atlas, update-on-change, a per-frame cap, and an Advisor rule |
| New Instances bump `PROTOCOL_VERSION` and project formats. Each is a breaking change for old clients | All new classes | Batch protocol bumps per tier; aliases for any renamed member; upgrade tests on old worlds |
| Scope creep into platform features (economy, discovery) against developer ownership | Section 2 "Not gaps" | Keep them N/A unless Paul decides otherwise; integrate with stores instead |

## 5. Recommended acceptance tests

Each item is done only when its tests pass in the repo and the named hand check is recorded. Hand checks follow the long-runs rule: Fedora at low parallelism, else the cloud.

| ID | Automated | Hand check |
|---|---|---|
| RP-01 | `axcenity-bots` 32 clients against a server on another machine: 0 lost reliable messages, corrections under 1% of moves, round trip and bandwidth per player recorded | PC hosts, Mac joins; then the test VM over the internet. A 15-minute session with chat, items, abilities and a reconnect |
| RP-02 | Two server processes doing 10,000 random `Update`s on 100 keys: final value equals the sum (no lost update); a session lock stops a second server and is freed after expiry; a corrupted row is refused and reported; ordered-store top-N matches a sort; SQLite to Postgres migration round trip | Kill a server mid-save; the player's data is the last committed version |
| RP-03 | Publish and subscribe between three servers within 500 ms on loopback; a memory-store sorted map and queue under concurrent writers; presence clears when a server dies | Two machines: a global announcement reaches both |
| RP-04 | A player moved between rooms and between two servers keeps their teleport data; a forged transfer request from a client is refused; transfer during a save loses nothing | Lobby to match and back on the egg deployment |
| RP-05 | Allowed host succeeds; private-range, redirect-to-private and oversize responses are refused; client scripts can't call it; each call is in the Shield log | — |
| RP-06 | 10,000 unreliable events under 10% emulated loss arrive out of order or not at all, never block reliable ones; a ClientScript can't flood (Shield rate limit) | — |
| RP-08 | Determinism: the same world gives the same results serial and parallel; a parallel write is an error; 8 Actors raycasting give ≥ 1.5× on S10k | — |
| RP-09 | Vertices edited from Lua are drawn and collide (when asked) the next frame; memory cap enforced; replicated to a joined client | — |
| RP-10 | A Button on a part is clickable through the camera ray and by gamepad focus; a ViewportFrame draws a model with its own camera; VRAM stays in budget with 50 of them | Beginner builds a shop sign and an item preview from the Learn page |
| RP-11 | Beam between two Attachments follows them; trail length is time-based; highlight shows through walls when asked; all three in screenshots at Low and Ultra | — |
| RP-12 | Drag a part on a plane and on an axis with physics on; server-validated in multiplayer; UI drag reorders an ItemGrid | — |
| RP-13 | A wide agent avoids a gap a narrow one fits; an area cost changes the route; a jump link is taken; 50 agents cross without overlap | — |
| RP-16 | Each constraint holds its rule within tolerance for 600 steps; breaks at its limit; round-trips in the world file | — |
| RP-17 | Blast pushes bodies by distance falloff, breaks joints within its radius, and damages a Health through a ForceField only when allowed; replicated | — |
| RP-20 | Profiler frames from a built game and from `axcenity-server` reach the editor over an authenticated connection; a wrong key is refused | Profile the Overgrown Street build on Fedora |
| RP-21 | Installer and update round trip on each OS: install, update by delta, roll back, verify signatures | Windows VM and Mac install from the produced files |

## 6. Verification run for this assessment

Cloud container, `main` `c0b8493`, `cargo test` (no GPU, no audio device) for the crates behind sections 1–2's gameplay claims: core, physics, nav, character, anim, terrain, audio, sim, gameplay, net and save. Results: **1,359 passed, 0 failed, 18 ignored** (anim 241, audio 25, character 109, core 209, gameplay 85, nav 56, net 299, physics 194, save 33, sim 21, terrain 86, one doc test). GPU, editor and player suites were not re-run here. Their latest full run is the B0 check on Fedora (2026-12-01: 13 of 6,425 failed, none in these areas; [known-test-failures](../development/known-test-failures.md)).

## Area by area

The classification behind sections 1 and 2. Evidence is the main file or test.

### Rendering and environment

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Lighting, shadows, PBR materials | Future lighting, SurfaceAppearance, MaterialVariant | Cascaded and ray-traced shadows, probes, SSGI, clear coat, parallax ([rendering/](../rendering/)) | Surpasses |
| Sky, atmosphere, clouds, time of day | Sky, Atmosphere, Clouds, ClockTime | Physically based atmosphere, HDR sky images, stars, clouds, weather and seasons | Surpasses |
| Post effects | Bloom, Blur, ColorCorrection, DoF, SunRays, ColorGrading | All of these plus film grain, chromatic aberration, lens flare, motion blur, vignette, exposure, AgX | Surpasses |
| Particles | ParticleEmitter, flipbooks | GPU particles, curves, collisions, sub-emitters, Effect tab ([particles.md](../rendering/particles.md)) | Surpasses |
| Fire, Smoke, Sparkles | Classes | Particle presets in the Effect tab | Meets |
| Beam, Trail, Highlight | Classes | Missing; OutlineEffect is screen-wide (RP-11) | Missing |
| Decals and textures | Decal, Texture | Decal, ProjectedDecal | Meets |
| Ray tracing | None | Optional, off by default | Surpasses |
| EditableImage, EditableMesh, VideoFrame | Classes | Missing (RP-09); video: none | Missing |
| Orthographic camera, sprites | RDC26 | Missing (RP-27) | Missing |

### Physics, constraints and destruction

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Rigid bodies, assemblies, materials, collision groups, CCD | Yes | rapier 0.36, interpolation, `physics` ~200 tests | Meets |
| Constraints | ~20 kinds | 14 kinds: hinge, prismatic, cylindrical, ball socket, rod, rope, spring, weld, align position and orientation, linear and angular velocity, VectorForce, Torque. Missing seven (RP-16) | Partial |
| Runtime CSG | GeometryService | `UnionAsync`, `SubtractAsync`, `IntersectAsync` ([solid-modeling.md](../architecture/solid-modeling.md), `csg` sample) | Meets |
| Destruction | Explosion breaks joints | Fracture, progressive destruction, replicated (AP3) | Surpasses |
| Explosion | Class | Particle preset only (RP-17) | Missing |
| Water and buoyancy | Terrain water, BuoyancySensor | WaterVolume, terrain water, buoyancy and drag, CPU waves (AP1) | Meets |
| Aerodynamics, fluid forces | Fluid forces | Missing (AP4/AP5) | Missing |
| Ropes and cloth | RopeConstraint; cloth via layered clothing | RopeConstraint; rapier soft bodies not yet Instances (AP6) | Partial |

### Characters and movement

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Humanoid states, walking, jumping, climbing, swimming, seats | Humanoid, ControllerManager | Humanoid states incl. Swimming and Climbing (`gameplay/src/humanoid.rs`), Seat, VehicleSeat | Meets |
| Movement feel and traversal | Scripted | AP2 settings, mantle, vault, ledge, wall jump, slide (`character` ~110 tests) | Surpasses |
| First and third person, shift lock | Camera modes | FirstPersonController, ThirdPersonController, camera tests | Meets |
| Client prediction | Server authority (2026) | Characters (MP6a); bodies not (RP-07) | Partial |
| Ragdolls | Scripted | Ragdoll class (passive); active ragdolls AP7 | Meets |
| Avatar customization | HumanoidDescription, layered clothing, Avatar Setup | AvatarLook, Character Studio, clothing fitting on own bodies; no auto-setup for imported ones (RP-24) | Partial |

### Animation, rigging and IK

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Playback, priorities, blending, markers | Animator, AnimationTrack | Same API, `GetMarkerReachedSignal`, layers (`anim` tests) | Meets |
| State machines and blend spaces | Animation Graphs (July 2026) | State machines, blend spaces, inertialization, controller editor | Surpasses |
| Motion matching, retargeting | None | MM1–MM6, retarget profiles and panel | Surpasses |
| IK | IKControl | IKControl (`ik_control_tests.rs`), foot placement | Meets |
| Facial animation | FaceControls, camera capture | FaceControls, profiles, lip sync; no camera capture | Meets |
| Editor | Animation Editor, curve editor | Animation tab, dope sheet, curves, Sequencer, Render Movie | Surpasses |

### AI and pathfinding

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Path queries from scripts | PathfindingService | PathService, `Blocked`/`Unblocked` | Meets |
| Agent sizes, costs, modifiers, links | AgentParameters, PathfindingModifier, PathfindingLink | One profile, 4-way grid (RP-13) | Partial |
| Agents, steering, perception, behaviour trees | Scripted | NavigationAgent, perception events, behaviour trees (`nav` tests) | Surpasses (no Lua leaf, RP-14) |
| AI on the dedicated server | Yes | `server/src/npc_tests.rs` | Meets |

### Terrain and water

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Sculpt, paint, generate, import heightmap | Terrain Editor | Terrain Studio, layers, biomes, procedural scatter, roads (PW1–PW7) | Surpasses |
| Caves and overhangs, voxel API | Voxels, ReadVoxels, FillBlock | Holes and mesh pieces; voxels wait on PW8 (RP-18) | Partial |
| Script API | Terrain methods | Raise, Lower, Smooth, Flatten, Paint, holes, water, queries | Meets |
| Grass and foliage | Decoration grass | GPU grass, Tree Studio, seasons, snow | Surpasses |
| Water look and swimming | Voxel water | Terrain water, WaterVolume, swimming state, AP1 buoyancy | Meets |

### Audio and spatial sound

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Sounds, groups, effects, roll-off | Sound, SoundGroup, effects; Audio API | Sound, SoundGroup, 8 effects, reverb zones, occlusion (`audio`, `core::sound` tests) | Meets |
| Routing graph, analyzer, microphone | AudioEmitter, AudioListener, Wire, AudioAnalyzer | Missing (RP-15) | Missing |
| Streaming, voice limits | Engine-managed | Whole decode on the frame thread (EA04-18, EA05-13) | Partial |
| Surface footsteps | Scripted | Built in, weather-aware | Surpasses |
| Voice chat, text-to-speech, speech-to-text | VoiceChatService, AudioTextToSpeech, AudioSpeechToText | Missing | Missing |

### UI and interaction

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Screen UI, layout, styling | ScreenGui, UI layouts, StyleSheets | Screen and elements, CSS with flexbox, nesting, themes and a component kit ([ui.md](../ui.md), `ui` tests) | Surpasses |
| Rich text, text input, scrolling, widgets | Yes | Rich text, TextInput, ScrollPanel, Slider, Toggle, Dropdown, ProgressBar | Meets |
| Billboards | BillboardGui | Billboard | Meets |
| UI on parts, 3D in UI | SurfaceGui, ViewportFrame | Missing (RP-10) | Missing |
| Prompts, click, drag | ProximityPrompt, ClickDetector, DragDetector | InteractPrompt, Clickable; no drag (RP-12) | Partial |
| Input actions, rebinding, gamepad | Input Action System | ActionService, `RebindAction`, Input settings, gamepad and focus navigation | Meets |
| Accessibility | Text scale, reduced motion | Text scale, contrast, reduced motion, remapping, focus | Meets |
| Localization | Auto-translation, LocalizationTable | Strings table, LocalizationService (RP-25) | Partial |

### Scripting and services

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Luau, types, autocomplete, modules, task library | Yes | Luau, bundled luau-lsp, completion, modules | Meets |
| Events, remotes, bindables | Yes | NetworkEvent/Function, ScriptEvent/Function | Meets |
| Unreliable remotes | UnreliableRemoteEvent | Missing (RP-06) | Missing |
| Parallel Luau | Actors | Missing (RP-08) | Missing |
| Tweens, tags, attributes, Debris | Yes | TweenService, TagService (hierarchical), attributes, Cleanup | Meets |
| HTTP | HttpService requests | JSON and GUIDs only (RP-05) | Partial |
| Gameplay services | Tools, Teams, leaderstats | Plus abilities, effects, stats, factions, items, quests, dialogue | Surpasses |

### Editor tools and plugins

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Explorer, Properties, move, scale, rotate, snapping, Combine | Yes | Yes (`editor` ~1,700 tests) | Meets |
| Script editor and debugger | Yes | Code tabs, breakpoints, stepping, watches (Play) | Meets |
| Plugin API | Plugin, toolbars, widgets | API 3: toolbars, dock widgets, handles, drawing, Properties rows, importers, commands | Meets |
| Specialist studios | Avatar Setup, material generator | Model, Character, Tree and Terrain Studios, Sequencer, UI Designer, node graph | Surpasses |
| AI | Assistant, Studio MCP | MCP (42 tools); no built-in assistant (deferred by design) | Meets |
| Device emulator | Yes | Missing (RP-19, AXP7) | Missing |
| File-based workflow | Script Sync | Whole project as files | Surpasses |

### Asset import and prefabs

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Import formats | FBX, glTF, OBJ | glTF, FBX, OBJ, USD, Alembic (convert-on-import), presets | Surpasses |
| Reusable objects | Packages | Linked prefabs with overrides, nesting, variants; `.axpkg` with dependencies | Surpasses |
| Store | Creator Store | Depot (CC0 sources), no community uploads (RP-23) | Partial |
| Asset checks and cooking | Automatic on upload | Asset Check, cooked packs, texture compression, LODs | Meets |

### Multiplayer and replication

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Client-server replication, ownership, streaming | Yes | `net` ~300 tests, streaming, interest by distance | Meets |
| Secure connections, anti-cheat | Platform | TLS tokens, encrypted netcode, Shield | Surpasses |
| Lag compensation, replays | Not built in | Built (`lag_tests`, `replay_tests`) | Surpasses |
| Several clients in Play | Yes | Yes | Meets |
| Two real computers | Platform-proven | Never run (RP-01) | Unverified |

### Persistent data and cross-server services

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Player data | DataStore (tables, versions, ordered) | SaveService scalars per UserId, local file (RP-02) | Partial |
| Save slots, checkpoints | Scripted | Built in | Surpasses |
| Cross-server messaging, memory store | MessagingService, MemoryStoreService | Missing (RP-03) | Missing |
| Teleport | TeleportService | Rooms and redirect, console only (RP-04) | Partial |
| Matchmaking | MatchmakingService | Steam lobbies, rooms; no provider-neutral layer (AE-10.2) | Partial |

### Debugging and profiling

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Frame and script profiling | MicroProfiler, Script Profiler | Profiler, script profiler (`profile_tests.rs`), Usage tab, Tracy | Meets |
| Memory | Developer Console | Memory breakdown (G7) | Meets |
| In-game console | Developer Console | Game Console (F9), server console, RCON | Meets |
| Live game and server profiling | Yes | Editor Play only (RP-20) | Partial |
| Optimization advice | Creator Hub performance dashboard | Performance Advisor with previewed, undoable fixes; Asset Check | Surpasses |

### Mobile, console and VR

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Android, iOS | Yes, plus standalone apps (RDC26) | AXP1 groundwork only (RP-19) | Missing |
| VR | VRService | AXP4/AXP5 outlines | Missing |
| Consoles | Xbox, PlayStation | — | N/A (public repo) |
| Web | Chrome play (RDC26) | AE-16 | Missing |
| Desktop | Windows, macOS | Windows, macOS, Linux | Surpasses |

### Collaboration, publishing and hosting

| Capability | Roblox | Axcenity | Status |
|---|---|---|---|
| Real-time collaboration | Team Create, collaborative editing | Collaborate: live shared scripts, roles, host handoff, Git sync; two machines over Tailscale passed | Meets |
| Version history | Yes | Per-save history, AutoRecover, Git | Meets |
| Publish | One-click to Roblox | Build Game for three systems, signed; no installers, updates or store upload (RP-21) | Partial |
| Hosting | Roblox-run, autoscaled | Dedicated server, rooms, RCON, Pelican/Pterodactyl egg, relay, Steam P2P | Surpasses for ownership; autoscaling N/A |
| Monetization, discovery, analytics | Platform | N/A; opt-in analytics is R19's | N/A |
