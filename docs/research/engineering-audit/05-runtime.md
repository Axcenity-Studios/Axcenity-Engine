# 05 — Runtime, physics, animation and gameplay systems

Agent 05, audit of main `6044416` (2026-11-30), read-only. Scope: `sim`, `physics`, `character`, `anim`, `audio`, `gameplay`, `ui` (runtime), `nav`, `terrain`, `procedural`, `avatar`, the player runtime loop and editor Play; the architecture docs game-systems, physics, navigation, play-mode, streaming; research docs animation-production, motion-matching, facial-animation, procedural-worlds, vfx-editor.

## Summary

The runtime is in good shape for a single-player game or a listen-server game. Its strongest parts are architectural. Every host runs one data-driven frame `Schedule` (M1), with golden order tests (`crates/sim/src/steps.rs:29-75`, `crates/sim/src/golden.rs`). Physics is a fixed 60 Hz rapier step with render interpolation (G3) and a documented one-line vendored patch. The animation stack is unusually complete for an engine this size. It has state machines with layers, 1D blend trees and 2D blend spaces, IK with foot placement, retargeting with profiles (G16, AP1–AP3), inertialization, and motion matching (MM1–MM6, now built). Faces have LOD and lip sync (F1–F7), and VFX (R17) is complete. Editor Play and the standalone player share the schedule, so they differ only in host glue (`HostIo`), and very little logic is duplicated.

The top three problems:

1. **The dedicated server runs no NPCs.** `axcenity-server` skips `humanoids`, `agents.*`, `characters.step` and `animators`, and devices that follow a server skip them too. NavigationAgents, behavior trees, Humanoid `MoveTo` and animation events therefore do nothing in a dedicated-server game. Editor Run (G14) does run them, so it hides the problem (EA05-01).
2. **Gaps in the player-facing character experience.** The third-person camera has no collision and goes through walls. There is no mouse-sensitivity or invert setting. The character can't push dynamic bodies or ride moving ones. Root motion teleports the MeshPart with no collision test (EA05-03, -04, -05, -06).
3. **AI and navigation are thin compared with peers.** All agents share one hard-coded navmesh profile, with no agent radius, no avoidance between agents and no off-mesh links. Scripts have no path-query API. Behavior trees have 9 fixed node kinds and can't call Lua. Perception and Chase see only the first Player. NavigationAgent and Humanoid `MoveTo` are two separate NPC movement systems (EA05-02, -08, -09, -10, -11).

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| Frame schedule (M1) | 1 | `crates/sim/src/{schedule,steps,host,golden}.rs` | One table for 4 hosts; drift table has one entry; golden tests per host |
| Host-glue split (player vs editor Play) | 2 | `crates/player/src/host_io.rs`, `crates/editor/src/play.rs:1019-1290` | Shared schedule; small helpers duplicated (EA05-14) |
| Fixed-step physics + interpolation (G3) | 1 | `crates/physics/src/lib.rs:633-706`, `blend.rs` | 60 Hz accumulator, ≤10 steps, CCD on (`sync.rs:590-592`); 120–240 fps hand check still open |
| rapier vendored patch | 1 | `vendor/README.md:12-31`, `Cargo.toml:387-391` | One documented change (contact recycling with hooks); not yet upstreamed (EA05-20) |
| Joints, movers, vehicles, fracture, ragdolls | 1 | `physics/src/{joints,movers,vehicles,fracture}.rs`, `anim/src/ragdoll.rs` | Mature, tested |
| Scene queries | 1 | `physics/src/query.rs` | A second spatial index (ball tree, PI-17) built from the World, not rapier's broadphase; deliberate (see "not recommended") |
| Kinematic character controllers | 3 | `crates/character/src/lib.rs` (1,932 lines) | Ray-probe movement is solid; Fixed-body teleport per frame, no pushing, rides only anchored parts, camera without collision |
| Humanoid (gameplay) | 2 | `gameplay/src/humanoid.rs` | States without Swimming/Climbing behaviour; not stepped on the dedicated server |
| Animation state machines, blending, layers | 1 | `anim/src/controller.rs`, `blend_space.rs`, `files.rs:738-745` | Override/Additive layers, phase-matched blending |
| Animators host | 3 | `anim/src/animators.rs` (2,421 lines) | Works; oversized; no body-animation LOD (EA05-12, -16) |
| IK / foot placement | 1 | `anim/src/ik.rs`, `ik_control.rs`, `feet.rs` | Two-bone exact + FABRIK |
| Retargeting (G16) | 1 | `anim/src/retarget.rs`, `retarget/{roles,profile,check}.rs`, `editor/src/animation/retarget_panel.rs` | AP1–AP3 done; roadmap rows are outdated |
| Root motion | 3 | `anim/src/animators.rs:2112-2151` | Writes `Position` directly, with no collision and only on game hosts (EA05-06) |
| Motion matching (MM1–MM6) | 4 | `anim/src/{inertialize,trajectory,motion_set,motion_db,motion_match}.rs` | Built and unit-tested; search on the main thread; waits on a licensed dataset |
| Facial animation (F1–F7) | 1 | `anim/src/{face,face_play,face_world,lip_sync}.rs` | Has LOD; replication done |
| Audio (G8) | 2 | `crates/audio/src/lib.rs`, `sim/src/occlusion.rs` | Roll-off, occlusion, buses and reverb zones; every sound fully decoded on the frame thread; no voice limit (EA05-13) |
| Particles / VFX (R17) | 1 | `scene/src/particles.rs`, `docs/rendering/particles.md` | CPU and GPU paths, collisions, sub-emitters, presets |
| Runtime UI | 2 | `crates/ui/src/*` | Rich CSS/flex UI and gamepad focus; whole layout redone every frame (3.6 ms for 500 elements, EA05-15) |
| Input (actions, rebinding, gamepad) | 2 | `core/src/input.rs`, `script/src/input.rs`, `ui/src/gamepad.rs` | Action map, `RebindAction`, ContextActionService priorities; no sensitivity/invert/haptics; gilrs lives in `ui` |
| Navmesh, paths, steering | 2 | `nav/src/{lib,builder,shared,path,agents}.rs` | Grid columns, incremental worker rebuild; one hard-coded profile, no radius, no links, no avoidance |
| Perception | 3 | `nav/src/perception.rs:66-90` | Senses only `player_character` (first Player) |
| Behavior trees | 2 | `nav/src/behavior.rs:64-74` | 9 node kinds, no blackboard, no Lua leaf |
| GameSystem hooks (L7) | 2 | `script/src/system.rs`, `gameplay/src/*` | Lua API via the trait; frame steps still hard-wired in `sim` (EA05-17) |
| Gameplay systems (abilities, tools, health, dialogue, quests, debris) | 1 | `gameplay/src/*` | Tested on both sides |
| Terrain + procedural (PW1–PW7) | 1 | `terrain/src/*`, `procedural/src/*` | PW8 voxel spike waits on a benchmark; one cross-machine determinism risk (EA05-18) |
| Weather | 2 | `scene/src/weather.rs` (2,616 lines), `weather/prints.rs` | Visual only; file oversized (EA05-16) |
| Avatar data / fitting | 1 | `crates/avatar/src/*` | Data and fitting only; spring bones planned under CO11, not built |
| Swimming / buoyancy | 6 | `gameplay/src/humanoid.rs:72-73` | Terrain water exists but has no gameplay or physics effect |
| Third-person camera collision | 6 | `character/src/lib.rs:1834-1884` | No probe between the pivot and the camera |
| Script pathfinding API | 6 | (none in `script/src/definitions/tables.rs`) | Only `Agent.Destination` and `Humanoid:MoveTo` |

## Findings

### EA05-01 — The dedicated server steps no NPCs, Humanoid MoveTo or animation
- **Status:** 3 (implemented but architecturally problematic: hosts disagree)
- **Evidence:** In `crates/sim/src/steps.rs:32-37,61` the steps `characters.step`, `humanoids`, `agents.step`, `agents.sensed` and `animators` run on `GAME` hosts only, and `GAME = PLAYER|EDITOR_PLAY|TEST` (`schedule.rs:35`). The server's order in `crates/sim/src/golden.rs:54-62` has none of them. `crates/server/src/main.rs:519-524` says "agents, animation … belong to players' devices". But a device that follows a server "doesn't step Humanoids, players, agents…" (`docs/architecture/networking.md:67`), and `steps.rs:204-207` and `183-185` return early when `following`. Editor Run (G14) uses `Schedule::for_host(Hosts::EDITOR_PLAY)` (`crates/editor/src/play.rs:193`), so it does run them, while `docs/architecture/play-mode.md:29` says Run plays "the way axcenity-server runs it". No test in `crates/net` or `crates/server` covers a NavigationAgent or `MoveTo`.
- **Impact:** In any game hosted by `axcenity-server`, NPCs stand still. Behavior trees never tick, perception never fires, `MoveToFinished` never fires, and server-side `AnimationTrack` marker and keyframe events never fire. A game tested with Play, Run or a listen server works, then breaks only on the dedicated server. That is a correctness trap for the multiplayer focus (`docs/development-policy.md:73`).
- **Recommendation:** Let the server run `humanoids`, `agents.step` and `agents.sensed`. Let `characters.step` run on the server for controllers that no player drives. NPC Humanoids are server-authoritative, as players' characters are under ADR-0029. Give the server an opt-in `animators` step limited to Animators whose events have server handlers, or whose model is a hitbox owner (see EA05-07). Make Run use a schedule that matches the server's for these steps, or record each remaining difference as a `DRIFT` line with a reason.
- **Acceptance:** `golden.rs` SERVER lists `humanoids`, `agents.step` and `agents.sensed`. A new headless test runs `axcenity-server`'s frame (or `Schedule::for_host(SERVER)` with a `Server`-like `HostIo`) on the `behavior` sample: the Guard reaches its first patrol point in ≤ 5 s of game time, a Humanoid `MoveTo` fires `MoveToFinished(true)`, and a joined bot sees the NPC move by > 10 units through replication. Run in the editor and the server produce the same step list for these steps (golden test).
- **Priority:** P1 · **Size:** M · **Extends:** NEW (multiplayer readiness; ADR-0029, G14 follow-up) · **Compares:** Roblox runs Humanoids, PathfindingService and Animators on the server. Unreal's AIController and BT run on the server, and the server ticks animation for montage notifies.

### EA05-02 — Perception and Chase Player see only the first Player
- **Status:** 3
- **Evidence:** `nav/src/perception.rs:66-69` (`Player::find` uses `axcenity_character::player_character`) and `nav/src/agents.rs:154`. `character/src/lib.rs:1004-1040` (`player_character` → `active_id` returns the first Player's controller). `docs/architecture/navigation.md:86` says "the player character".
- **Impact:** On a listen server, and on the server once EA05-01 is fixed, guards ignore every player but the first. `SeesPlayer`, `HearsPlayer` and `PlayerSensed(sense)` can't say which player.
- **Recommendation:** Sense every Player's character (and, optionally, Instances with a tag such as `Sensed`). Keep a per-agent target set. Add `PlayerSensed(sense, player)` and a `Target` property; the old one-argument form stays compatible. Chase picks the nearest sensed target. Cost stays bounded: at most 2 rays per (agent, character) pair in range and in front, with an overall per-frame ray budget like G8's (`sim/src/occlusion.rs`).
- **Acceptance:** In a test with two characters, an agent facing the second player fires `PlayerSensed("Sight", player2)` and chases player2. With 32 agents and 16 players, perception stays under the budget, measured in `agent_tests`.
- **Priority:** P1 · **Size:** M · **Extends:** NEW (follows EA05-01) · **Compares:** Unreal AIPerception senses any registered stimulus source. Roblox games query every player.

### EA05-03 — Third-person camera has no collision (passes through walls)
- **Status:** 6
- **Evidence:** `character/src/lib.rs:1834-1884` (`pose_camera` puts the camera at `pivot − forward × CameraDistance` with no query). The only camera ray in scripts is the mouse hit (`script/src/camera.rs:793-806`). No "popper", "spring arm" or occlusion code exists anywhere (searched).
- **Impact:** With a wall behind the character the camera sits inside or behind geometry and the view is blocked. This is the most visible game-feel defect for a Roblox-style third-person template.
- **Recommendation:** Add a sphere cast (`physics::shapecast` with a ball of radius about 0.2–0.3) from the look-at point to the wanted camera position. Filter it like the character's probes (skip the body, sensors and `CanQuery` off). Pull the camera in to the hit, then ease it back out over about 0.15 s. Expose it as a `CameraCollision` (on) property on the controller. Move the camera code out of the 1,932-line `lib.rs` into `character/src/camera.rs` while doing this.
- **Acceptance:** A test with a wall 3 units behind a character at `CameraDistance` 10: `Controllers::view` stays ≥ 0.2 units in front of the wall's face. With the wall removed the distance returns to 10 within 0.5 s. With `CameraCollision` off the old position is kept. The cost is one shapecast per frame per viewed controller.
- **Priority:** P1 · **Size:** S · **Extends:** NEW · **Compares:** Roblox Popper camera, Unreal `USpringArmComponent` probe, Unity Cinemachine Deoccluder, Godot `SpringArm3D`.

### EA05-04 — No look sensitivity, invert-Y or stick speed settings
- **Status:** 6
- **Evidence:** `character/src/lib.rs:47` (`MOUSE_SENSITIVITY: f32 = 0.003`), `:87` (`STICK_LOOK_SPEED`), `:203-204`. No such field in `core/src/ui_settings.rs` (searched "sensitivity", "invert").
- **Impact:** Players can't tune the look speed, an expected and accessibility-relevant option. Games can't offer it either.
- **Recommendation:** Add `MouseSensitivity`, `GamepadLookSensitivity` and `InvertLook` to the game UI settings, saved with the existing rebinds (`core/src/input.rs:19-21` `REBIND_PREFIX` scheme). Have `MoveInput::from_actions` scale the Look axis by them. Show them in the game menu next to rebinding.
- **Acceptance:** Setting sensitivity to 2.0 doubles the yaw change for the same mouse delta (unit test). `InvertLook` flips pitch. Values survive a restart of the player.
- **Priority:** P2 · **Size:** S · **Extends:** NEW (UserGameSettings / accessibility) · **Compares:** Roblox `UserGameSettings.MouseSensitivity`; standard in Unity and Unreal games.

### EA05-05 — Characters can't push dynamic bodies or ride moving physics bodies
- **Status:** 3
- **Evidence:** `character/src/lib.rs:940-956` (`keep_kinematic` sets `Anchored = true`, so rapier sees a Fixed body teleported once a frame). `:1778-1784` (`standing_on` rides only anchored parts: "A part physics moves isn't ridden"). Test `character/src/tests.rs:175` (`a_wall_stops_the_character_and_a_crate_still_falls`). ADR-0007 ("Pushing and being pushed are hand-written").
- **Impact:** Crates behave like walls. A physics-driven platform (a prismatic-motor lift, a boat, an unseated car's roof) slides out from under the character. A Fixed body teleported into a dynamic one gives contact impulses with no velocity behind them, so stacks jitter when touched.
- **Recommendation:** Keep the kinematic controller (ADR-0007). (a) Use rapier's `KinematicPositionBased` for character bodies via a physics-API "held kinematic" flag, so contacts know the character's velocity. (b) When the move probe hits an unanchored, unseated part, apply an impulse along the hit normal scaled by a new `PushForce` property and the part's mass (`physics::Mass`), and let the character keep `min(1, PushForce/mass)` of its speed. (c) Let `Footing` ride unanchored bodies, using their velocity from the last step, as `carry` does for anchored ones.
- **Acceptance:** A 1×1×1 Plastic crate moves ≥ 2 units in 1 s when walked into at WalkSpeed 16, and a crate of mass 1,000 doesn't move. A character standing on a PrismaticConstraint lift rising 4 units/s stays within 0.1 units of its top. The S10k Characters step doesn't regress by more than 5%.
- **Priority:** P2 · **Size:** M · **Extends:** ADR-0007 follow-up · **Compares:** Roblox Humanoid pushes physically; Unreal CharacterMovement has `bEnablePhysicsInteraction` and `PushForceFactor`; Godot `move_and_slide` rides moving platforms with velocity.

### EA05-06 — Root motion bypasses the controller: no collision, client-only
- **Status:** 3
- **Evidence:** `anim/src/animators.rs:2112-2151` (`move_by_root_motion` adds to the MeshPart's `Position`/`Orientation` directly). `docs/rendering/animation.md:37` ("root motion suits anchored characters"). Animators run on GAME hosts only (`sim/src/steps.rs:61`). Motion matching's `"move_by": "Animation"` uses the same path (`docs/research/motion-matching.md:65`).
- **Impact:** A root-motion lunge, vault or motion-matched walk goes through walls and floors. It moves only the skinned MeshPart, not the character's other parts or the controller's body. It also isn't seen by the server, so under ADR-0029 a player's root motion would be corrected away.
- **Recommendation:** When the animated MeshPart belongs to a character controller, hand the frame's root travel to `Controllers` as a requested displacement. It is consumed in the next `characters.step` with the controller's normal ray-probe slices, so walls and slopes stop it. Send it through the existing `predict.rs` `Drive` so the server applies the same motion. Keep the direct write for parts that aren't characters (props, cutscenes).
- **Acceptance:** A clip with 5 units of forward root motion played toward a wall 2 units away stops the character at the wall (within `SKIN`). In Play with two clients at 100 ms emulated latency, a root-motion dash causes no prediction correction larger than 0.5 units.
- **Priority:** P2 · **Size:** M · **Extends:** Phase 39 root motion, MM4 D3 · **Compares:** Unreal CharacterMovement consumes root motion through its sweep and replicates montage root motion; Unity applies it through `OnAnimatorMove` → `CharacterController.Move`.

### EA05-07 — The server has no posed skeletons: no bone-accurate hitboxes or server animation events
- **Status:** 6
- **Evidence:** Animators run only on GAME hosts (`sim/src/steps.rs:61`, `golden.rs:54-62`). `physics::raycast_rewound` (`physics/src/query.rs:673`) tests part poses only. A Ragdoll's body parts follow the animation only where Animators run (`docs/architecture/physics.md:38`).
- **Impact:** Server-authoritative melee and headshot detection can only use the character's box or hull. Sword-socket attachments and limb parts don't move on the server.
- **Recommendation:** Make this opt-in so the server doesn't pay for every character. On the server, pose only Animators whose model carries hitbox parts (Ragdoll bodies, or a `Hitbox` tag), on the existing posing pool. Place those parts, then let `raycast_rewound` use them. Optionally pose at a reduced rate (see EA05-12).
- **Acceptance:** A server-side test: a ray aimed at an animated character's raised hand hits the hand's hitbox part while the clip holds the hand up, and misses at rest. 64 posed characters cost ≤ 0.5 ms on the server bench (baseline 6 µs/character from `docs/research/performance-initiative/baselines.md:163`).
- **Priority:** P2 · **Size:** L · **Extends:** NEW (pairs with EA05-01; Phase 81 lag compensation) · **Compares:** Roblox R15 animates Motor6D limbs on the server; Unreal can tick montages and bones on the dedicated server (`VisibilityBasedAnimTickOption`).

### EA05-08 — Navmesh has one hard-coded profile, no agent radius, no links, no avoidance
- **Status:** 2
- **Evidence:** `nav/src/lib.rs:52-74` (`NavSettings` has `cell_size`, `agent_height`, `max_slope` and `max_step`, but no radius). `nav/src/shared.rs:126` (always `NavSettings::default()`), and no project or Workspace setting reads into it (searched). `docs/architecture/navigation.md:15` (cells grow past 4M columns, so a 4 km world degrades to 2-unit cells), `:46` (4-way A*), `:82` ("characters and other agents aren't in the mesh, so agents walk through them").
- **Impact:** Games with small creatures or large vehicles can't tune the mesh. Wide agents clip corners. Crowds overlap. Jumps, ladders and teleporters can't be part of a path. Controllers whose `MaxSlopeAngle`/`MaxStepHeight` differ from 45°/1 get paths they can't walk.
- **Recommendation:** Extend the existing grid; don't replace it. (1) Add a `NavigationSettings` object in the Workspace (cell size, height, slope, step, **radius**) feeding `SharedNavMesh`. Radius means eroding cells within `radius` of an edge, which is cheap on the grid. (2) Allow at most a few profiles (separate `SharedNavMesh` per profile) only when a project asks for them. (3) Add `NavigationLink` Instances (two Attachments, cost, bidirectional) as extra A* edges. (4) Add simple separation steering between agents and characters (RVO-lite) inside `Agents::step`.
- **Acceptance:** A 1-unit-wide corridor is unwalkable with radius 1 and walkable with radius 0.4. A `NavigationLink` across a 6-unit gap lets `find_path` connect two regions. 50 agents sent to one point end with no two bodies overlapping more than 10% of their radius. Agents' median on S10k stays within 10% of today's 0.36 ms.
- **Priority:** P2 · **Size:** L · **Extends:** NEW (nav; I7/M13 follow-ups) · **Compares:** Roblox `CreatePath{AgentRadius, AgentHeight, AgentCanJump, Costs}`, `PathfindingLink` and `PathfindingModifier`; Unity agent types, NavMeshLink and avoidance; Unreal nav areas and links with RVO/Detour crowd.

### EA05-09 — Scripts can't ask for a path (no PathfindingService equivalent)
- **Status:** 6
- **Evidence:** No pathfinding or path API in `script/src/definitions/tables.rs` (searched "pathfind", "FindPath", "GetWaypoints", "ComputeAsync"), and `script` doesn't depend on `nav`. `docs/research/engine-gap-analysis.md:178` claims "pathfinding" is Done.
- **Impact:** Scripts can only hand a destination to an agent or Humanoid. They can't plan patrol routes, check reachability before choosing a target, price routes, draw a route on the HUD, or move custom NPCs. Roblox creators expect this API.
- **Recommendation:** Add a `gameplay` GameSystem service (Axcenity name, with `PathfindingService` as the deprecated alias per `docs/research/naming.md`) over the shared navmesh (`share_nav_mesh`). It needs `CreatePath(params)`, `path:ComputeAsync(from, to)` running off-thread against the current mesh snapshot, `GetWaypoints()`, `Status` and a `Blocked` event fed by mesh rebuilds. Reuse `NavMesh::find_path`, `connected` and `region_at`.
- **Acceptance:** Lua tests on both sides: waypoints start and end at the requested points and every consecutive pair is a `walkable_line`. An unreachable target gives `Status == NoPath`. Sliding an anchored door over the path fires `Blocked` within 0.6 s of game time. The API Reference and luau-lsp definitions list it (`system::DESCRIBED_SYSTEM_SERVICES`).
- **Priority:** P1 · **Size:** M · **Extends:** NEW (naming thread for the alias; L7 GameSystem pattern) · **Compares:** Roblox PathfindingService; Unity `NavMesh.CalculatePath`; Godot `NavigationServer3D.map_get_path`.

### EA05-10 — Behavior trees can't be extended: 9 node kinds, no Lua leaf, no blackboard
- **Status:** 2
- **Evidence:** `nav/src/behavior.rs:64-74` (`root`, `selector`, `sequence`, `sees_player`, `hears_player`, `chase_player`, `move_to`, `set_destination`, `wait`). `docs/architecture/navigation.md:100-117`.
- **Impact:** Any behaviour beyond patrol and chase means leaving the tree for scripts: attack, flee, use cover, play an animation, check Health. The tree editor then shows only part of the logic.
- **Recommendation:** Extend the existing graph format and editor, not a second AI system. Add (1) a **Run Function** leaf calling a named function from a ModuleScript (the `BehaviorModule` property), returning `"Success"`, `"Failure"` or `"Running"`. (2) **Attribute Is** / **Set Attribute** nodes, so Instance Attributes serve as the blackboard (they replicate and show in Properties). (3) Decorators **Inverter**, **Cooldown(s)** and **Repeat(n)**. Keep the 4,096-node and loop checks.
- **Acceptance:** A sample guard attacks via a Lua leaf when within 3 units and flees when Health < 30. Tree validation rejects a Run Function with no module. `BEHAVIOR_NODE_KINDS` still matches `blocks::behavior_tree::BEHAVIOR_NODES` (existing test).
- **Priority:** P2 · **Size:** M · **Extends:** NEW (Phase 16 follow-up) · **Compares:** Unreal BT tasks, decorators and Blackboard; Unity Behavior package; Godot uses addons such as LimboAI.

### EA05-11 — Two separate NPC movement systems: NavigationAgent and Humanoid MoveTo
- **Status:** 3
- **Evidence:** `nav/src/agents.rs:21` (an agent moves its parent's body kinematically onto `ground_at`, with steering, detours, perception and BTs). `gameplay/src/humanoid.rs:8, 740-770` (MoveTo paths on the same mesh and points the controller's `MoveDirection`, replanning when the target moves but with no detour or steering). The agent doesn't drive an Animator or the controller's gravity, jump or slopes. Humanoid MoveTo has no BT or perception.
- **Impact:** A creator has to pick between an animated, physical NPC (Humanoid) and a smart one (agent with BT and perception). Fixes get made twice.
- **Recommendation:** Let a `NavigationAgent` that sits beside a character controller (same Model) **drive** that controller: it writes `MoveDirection`, and jump at links (EA05-08), instead of moving the body itself. Humanoid `MoveTo` then uses the agent's steering and detour when one exists. Keep the direct mover for controller-less agents.
- **Acceptance:** An NPC with Humanoid + NavigationAgent + BT patrols with walk/run animation driven by `Controllers::intent`. It detours round a door shut mid-path, as the agent tests do. Humanoid `MoveTo` on a model with an agent fires `MoveToFinished(true)` after a detour.
- **Priority:** P2 · **Size:** M · **Extends:** M13 (shared mesh) follow-up · **Compares:** Unity NavMeshAgent with `updatePosition=false` driving an Animator/CharacterController; Unreal AIController driving CharacterMovement.

### EA05-12 — Body animation has no LOD or update-rate reduction
- **Status:** 2
- **Evidence:** Faces have distance LOD (`anim/src/animators.rs:1755-1830`, F7), but `update` poses every animated owner every frame (`animators.rs:562-700`). 1,000 characters cost 6.05 ms of the 6.40 ms simulation frame (`docs/research/performance-initiative/baselines.md:163,178`). The PI matrix's skeletal-LOD row asks for this measurement first (`matrix.md:65`).
- **Impact:** Crowds are CPU-bound on posing. The draw side already culls, but the Animators don't know about it.
- **Recommendation:** Extend the FaceLod pattern to body posing. By distance to the viewer (`set_viewer` already gives it), and off-screen: Full every frame; Reduced every 2nd to 4th frame, interpolating the last two poses; Off-screen advancing time only (events still fire), posing on visibility. Root motion and server hitboxes (EA05-07) always count as full.
- **Acceptance:** `stress:characters:high` Animation step goes from 6.05 ms to ≤ 2.5 ms with the same camera, and the near 50 characters still pose every frame. Animation events fire on the same frames as with LOD off (test).
- **Priority:** P2 · **Size:** M · **Extends:** PI-13 / PI matrix "Skeletal LODs" row, F7 pattern · **Compares:** Unreal Update Rate Optimization; Unity `Animator.cullingMode`.

### EA05-13 — Audio decodes every sound fully on the frame thread; no voice limit
- **Status:** 2
- **Evidence:** `audio/src/lib.rs:1100-1123` (`sound_data` decodes on first play, synchronously, inside the `audio` step). `:1168-1172` (`StaticSoundData::from_cursor`: the whole file in memory). `:467` (an unbounded `decoded` cache). Every Sound gets its own Kira track (`:1027, 1046-1068`), and group tracks have a fixed `sub_track_capacity(256)` (`:829`). Track creation fails with an error rather than evicting a quieter sound (`:1051, 1068`). There is no preloading of sounds (`player/src/preload.rs` has no sound path).
- **Impact:** The first play of a long music track hitches. A 3-minute stereo track decodes to about 70 MB as f32 frames and is held until reload. A busy scene (rain plus 200 footstep and impact sounds) hits track limits and errors instead of dropping the least audible sounds.
- **Recommendation:** (1) Use Kira's `StreamingSoundData` for sounds longer than N seconds (for example 15 s, or a `Streamed` property). (2) Decode short sounds on the asset loading workers and include them in `ContentProvider:PreloadAsync` and the player's preload. (3) Add a voice budget (for example 96 playing spatial voices) that silences the quietest by attenuated volume and `Priority`, then resumes them when budget frees.
- **Acceptance:** Starting a 5-minute OGG causes no frame over the median + 2 ms (`--bench` timeline), and memory for it stays ≤ 5 MB. 300 simultaneous one-shots produce no `Audio:` errors, and at most 96 are audible. A Profiler audio row shows voices playing and virtualised.
- **Priority:** P2 · **Size:** M · **Extends:** M5 (threaded loading, PreloadAsync) and G7 (memory) follow-up · **Compares:** Unity's `AudioClip` load types (Streaming, Decompress On Load) and voice limit; Unreal sound concurrency and virtualization; Godot streams OGG by default.

### EA05-14 — Host glue duplicated between the player and editor Play
- **Status:** 7 (redundant code)
- **Evidence:** `particle_surfaces` is identical at `player/src/host_io.rs:360-376` and `editor/src/play.rs:1511-1527`. Blend list building appears at `player/src/lib.rs:693-705` and `editor/src/play.rs:792-804`. The `PromptView` mapping appears at `player/src/lib.rs:760-770` and `editor/src/play.rs:360-370`. The overlay view gathering (inventory, abilities, quests, dialogue, chat, prompts) is done separately in `player/src/host_io.rs:264-292` and `editor/src/viewport.rs:1683-1702`, and the audio apply in `player/src/lib.rs:725-746` and `editor/src/play.rs:980-1000`. Test-only copies of sim steps sit in `player/src/lib.rs:748, 783, 793` (`fire_seated`, `fire_landed`, `fire_sensed`).
- **Impact:** Small today, but each new HUD element or presentation rule has to be added twice. The test copies can drift from `sim/src/steps.rs` and keep testing old behaviour.
- **Recommendation:** Move the pure helpers into the crates that own the types: `Sim::draw_blends() -> scene::Blends` (needs a `sim → scene` edge, so make it `scene::Blends::from(&[physics::Blend], alpha)` instead), `scene::surface_hits_from_physics`, `ui::PromptView::from(&ShownPrompt)`, and `ui::OverlayView::gather(&ScriptRuntime, &World)`. Replace the player's test-only step copies with calls to the `Schedule` (or `sim` step functions made `pub(crate)` for tests).
- **Acceptance:** Each of these helpers has exactly one implementation (grep). Player and editor tests pass unchanged. `#[cfg(test)] fn fire_*` copies are gone from `player/src/lib.rs`.
- **Priority:** P3 · **Size:** S · **Extends:** M1 follow-up · **Compares:** —

### EA05-15 — Runtime UI lays everything out again every frame
- **Status:** 2
- **Evidence:** `docs/benchmarks.md:477-481` (500-element inventory: 3.58–3.66 ms a player frame in the cloud container) and `:489` ("Nothing is kept between frames, so a retained layout … is the next step if a game's UI needs it").
- **Impact:** Inventory, shop and MMO HUDs of 1,000+ elements cost a large share of a 16.7 ms budget on mid-range CPUs. That is CPU the simulation needs.
- **Recommendation:** Keep Taffy and the CSS, and retain layout results per ScreenGui. Re-lay out only subtrees whose Instances changed (use `World::revised_since`, PI-17) or whose pseudo-class state changed (hover and press already rematch only affected subtrees). Paint from cached text and box items.
- **Acceptance:** `bench_inventory_ui` with the pointer still: ≤ 0.3 ms a frame. With the pointer moving over slots: ≤ 1.2 ms. Output draw items are byte-identical to a full layout (test over the UI kit screenshots, `ui_kit_shots.rs`).
- **Priority:** P2 · **Size:** L · **Extends:** M14 follow-up · **Compares:** Unity UI Toolkit and UMG retain layout and invalidate on change.

### EA05-16 — Oversized runtime files: `animators.rs`, `weather.rs`, `character/lib.rs`
- **Status:** 3 (maintainability)
- **Evidence:** `anim/src/animators.rs` is 2,421 lines. `update_one` alone runs about 450 lines (`:810-1261`). Face running (`:201-320, 1683-1835`), followers (`:714-810, 2003-2075`), ragdoll running (`:1843-1935`), trajectory and motion-matching helpers (`:2185-2335`) and clip/file loading (`:2337-2421`) are all inline. `scene/src/weather.rs` is 2,616 lines with about 835 lines of in-file tests (`:1781-2616`), the snow-cover `SkyGrid` (`:559-832`) and the surface-mask parser (`:172-267`). `character/src/lib.rs` is 1,932 lines mixing movement, the camera (`:140-230, 1429, 1834-1890`) and body queries.
- **Impact:** Review and merge friction. `update_one` is where EA05-06 and EA05-12 would land.
- **Recommendation:** Behaviour-neutral splits, via the `organize` skill: `animators/{face,follow,ragdoll_run,trajectory,load}.rs`, with `update_one` broken into its numbered phases (machine, tracks, ragdoll, identity, IK and feet, face). `weather/{sky_grid,surface_mask}.rs` plus `weather_tests.rs` (the pattern `prints_tests.rs` already follows). `character/src/{camera,probe}.rs`.
- **Acceptance:** No production file over 1,200 lines in these three areas. No public API change. Tests unchanged and passing. `update_one` ≤ 150 lines.
- **Priority:** P3 · **Size:** S–M · **Extends:** organize skill / NEW · **Compares:** —

### EA05-17 — GameSystem (L7) doesn't register frame steps; `sim` hard-wires gameplay calls
- **Status:** 2
- **Evidence:** `docs/research/engine-modernization-report.md:608` (L7 "registers its Lua API **and its schedule steps**"). `sim/src/steps.rs:187, 259, 266, 365, 411` call `axcenity_gameplay::step_humanoids`, `step_tools`, `step_abilities`, `step_health` and `place_tools` by name. `GameSystem` offers only `step` (inside `Context::step`) and `step_input` (`docs/architecture/game-systems.md:15-17`).
- **Impact:** A new built-in system, such as EA05-09's path service or a future water or swim system, has to edit `sim/steps.rs` and every golden list. The trait boundary L7 was meant to give is half there.
- **Recommendation:** Add `GameSystem::frame_steps() -> &[(anchor, Step)]`, consumed by `Schedule::for_host` through the existing `insert_after` (`sim/src/schedule.rs:109-112`). Move the five gameplay steps to it. The golden tests keep pinning the resulting order.
- **Acceptance:** `sim/src/steps.rs` no longer names `axcenity_gameplay::step_*`. `golden.rs` passes unchanged. A test system adds a step after `heartbeat` and sees it run on the hosts it names.
- **Priority:** P3 · **Size:** M · **Extends:** L7 · **Compares:** Unity's PlayerLoop insertion; Unreal tick groups.

### EA05-18 — Generated foliage relies on cross-machine identical `sin`/`cos`
- **Status:** 4
- **Evidence:** `docs/research/procedural-worlds.md:29` (D2: rule results are "made on every device" and collided). `terrain/src/noise.rs:56-61` (gradient from `angle.cos(), angle.sin()` through the platform's libm). ADR-0014 accepts no cross-machine determinism.
- **Impact:** A Windows server and a Linux client can disagree by one ulp in the noise. At a rule's threshold that adds or removes a plant whose collider exists on one side only, which shows up as prediction corrections near it (ADR-0029). The risk is rare but silent.
- **Recommendation:** Replace the 16 gradient directions with a constant table (exact literals). Add a golden test that pins a chunk's generated foliage hash, so both OS builds check it locally (no CI needed, ADR-0011).
- **Acceptance:** `noise.rs` calls no transcendental functions. A pinned-hash test for one Alpine chunk passes on Windows and Linux.
- **Priority:** P2 · **Size:** S · **Extends:** PW1 / ADR-0014 · **Compares:** —

### EA05-19 — No swimming, buoyancy or water volumes for gameplay
- **Status:** 6
- **Evidence:** `gameplay/src/humanoid.rs:72-73` (`Swimming`: "Reserved for water, which there isn't yet"). Terrain water exists (`terrain/src/brush.rs:421-423`, `docs/rendering/water.md`), but physics, characters and nav ignore it (searched "buoy", "swim").
- **Impact:** Water is decoration. Characters walk on the lake bed, boats can't float, and `HumanoidStateType.Swimming` never happens.
- **Recommendation:** Use terrain water levels (and later a `WaterVolume` part) as one query, `physics::water_at(point)`. (a) Physics: buoyancy and drag per assembly, from submerged volume approximated by sampling collider AABB points. (b) Character: a Swim movement mode (3D move, slower, surface bobbing) entered when the chest is under water, setting `Swimming`. (c) Nav: water cells are unwalkable unless the profile says it can swim.
- **Acceptance:** A density-0.5 block floats with about 50% submerged (±10%) within 3 s. A character entering 6-unit-deep water reaches `Swimming` and can surface with Jump. Agents' paths avoid water by default.
- **Priority:** P2 · **Size:** L · **Extends:** NEW (LE4 water follow-up) · **Compares:** Roblox terrain water with swimming and buoyancy; Unreal Water plugin buoyancy with CharacterMovement swimming.

### EA05-20 — Vendored rapier patch not upstreamed
- **Status:** 2
- **Evidence:** `vendor/README.md:12-31` (the change in `pair_update.rs`; "Drop the copy once upstream recycles pairs like these"). No issue or PR is referenced.
- **Impact:** Every rapier upgrade needs a manual carry-over and the physics tests.
- **Recommendation:** Open an upstream PR with the `a_stack_of_ice_blocks_stands_like_plastic` reproduction and link it in `vendor/README.md`.
- **Acceptance:** The README links an upstream PR or issue. When it merges, the `[patch]` entry is removed and the physics tests pass.
- **Priority:** P3 · **Size:** S · **Extends:** NEW · **Compares:** —

### EA05-21 — Motion-matching search on the frame thread, in lockstep
- **Status:** 4
- **Evidence:** `docs/research/motion-matching.md:65` (MM4: "searches every 0.1 s where the state machine runs (not yet on the pose threads)"). `anim/src/motion_match.rs:133, 158` (`since_search` starts at 0 for every matcher). One brute-force search costs 153 µs, or 47 µs by boxes (`motion-matching.md:67`).
- **Impact:** 20 NPCs entering the state together search on the same frame, a 3 ms (brute) or 0.9 ms (boxes) spike every 0.1 s.
- **Recommendation:** Start each matcher's `since_search` at a hashed offset in [0, `search_every`). Run searches in the existing posing job pass (`PoseJob`), with the result applied the next frame. Inertialization already hides one frame of latency.
- **Acceptance:** 40 matchers started together give a per-frame search time max/mean ratio ≤ 1.5 (bench). Main-thread animation time drops by the search share.
- **Priority:** P3 · **Size:** S–M · **Extends:** MM4 · **Compares:** Unreal Pose Search runs on worker threads.

### EA05-22 — Gamepad backend (gilrs) lives in the `ui` crate; no haptics
- **Status:** 3
- **Evidence:** `ui/Cargo.toml` depends on `gilrs`. `ui/src/gamepad.rs:1-19` (`Gamepads` reads devices). Host input is built in both `player/src/input.rs:35` and `editor/src/app/session.rs:1005`. No rumble or haptics API (searched "rumble", "haptic", "vibration").
- **Impact:** For AXP (mobile, web), the device backend is tied to the layout crate. Games can't give controller feedback.
- **Recommendation:** Move `Gamepads` (device polling) to a small input backend module beside `platform` (or behind a trait the AXP thread defines), leaving focus navigation in `ui`. Add `HapticService`-style rumble (Axcenity name plus alias) through gilrs force feedback where supported.
- **Acceptance:** `cargo tree -p axcenity-ui` shows no `gilrs`. A Lua `SetMotor(pad, "Large", 0.5)` reaches gilrs `ff` on Linux (hand check).
- **Priority:** P3 · **Size:** S · **Extends:** AXP thread (input backends); naming thread for the alias · **Compares:** Unity Input System haptics; Roblox HapticService.

### EA05-23 — Terrain ground has no per-material physical properties
- **Status:** 2
- **Evidence:** `docs/architecture/physics.md:40` ("Terrains and foliage keep the old values"), set in `physics/src/material.rs`.
- **Impact:** Ice and mud terrain layers grip like grass. Vehicles and rolling balls behave the same on every terrain material.
- **Recommendation:** Give terrain heightfield triangles friction and restitution from the dominant layer weight at the contact. Use rapier's contact-modification hook already in place (`material::Weighted`), with the triangle index mapping to a material cell.
- **Acceptance:** A crate slides at least 3 times further on an Ice-painted slope than on Grass (test). The physics bench doesn't regress by more than 5%.
- **Priority:** P3 · **Size:** M · **Extends:** Phase 34 materials · **Compares:** Roblox terrain materials carry physical properties.

## Outdated docs

| Doc | What it says | What the code does |
|---|---|---|
| `docs/research/competitive-development-roadmap.md:943, 965` (§8.5, §9) | Motion matching is a future feature and "Deferred" | MM1–MM6 are built (`anim/src/motion_match.rs`, `motion_db.rs`; `docs/research/motion-matching.md:62-67`) |
| `docs/research/competitive-development-roadmap.md:664` (§6.7), matrix row "Humanoid retargeting", §12 row 10 | "Later: a hand-edited role map, retargeting profiles and fingers" | AP1–AP3 are done: `anim/src/retarget/{roles,profile,check}.rs`, `editor/src/animation/retarget_panel.rs`; `motion-matching.md:3` says so |
| `docs/research/motion-matching.md:69, 78` | "MM3 onward waits for a dataset"; recommendation "Build MM1 and MM2 when animation work is next scheduled" | All six stages are built; only the dataset and a real-data evaluation remain |
| `wiki/Engine-Systems/Navigation-and-AI.md:17` | "steps NavigationAgents with local avoidance" | No avoidance between agents or characters (`docs/architecture/navigation.md:82`; no avoidance code in `nav/src/agents.rs`) |
| `docs/research/engine-gap-analysis.md:5, 134, 140, 151, 160, 163, 178` | Status line says G10 and G12–G16 are open; rows say interpolation, occlusion and roll-off are "None", retargeting is a "Mixamo-named template only", and pathfinding is "Done" | G3, G8, G10, G12, G14, G15 and G16 are built (roadmap §12). There is no script pathfinding API (EA05-09). The disclaimer covers the analysis text but not the status line |
| `gameplay/src/humanoid.rs:72` | `Swimming`: "Reserved for water, which there isn't yet" | Terrain water exists (`terrain/src/brush.rs:421`, `docs/rendering/water.md`); only swimming is missing |
| `docs/architecture/physics.md:31` | "There are no rigs yet; when bones exist they should read the same wind" | Rigs, skinning and ragdolls exist; bones don't read the wind (spring bones are planned under CO11) |
| `wiki/Architecture/Architecture-Decisions/ADR-0007-…md:27` | The fixed-step option's downside is "No interpolation yet" | G3 interpolation is built (`physics/src/blend.rs`); the ADR has no consequence line pointing to it |
| `crates/server/src/main.rs:519-524` vs `docs/architecture/networking.md:67` | Server: agents and animation "belong to players' devices". Networking: following devices don't step agents | Neither steps them (EA05-01) |
| `docs/architecture/play-mode.md:29` | Run is "the way axcenity-server runs it" | Run uses the EDITOR_PLAY schedule (`editor/src/play.rs:193`) and steps agents, Humanoids and Animators, which the server doesn't |

## Deliberately not recommended

- **Replacing the kinematic character controller with a dynamic-body or rapier `KinematicCharacterController`.** ADR-0007's reasons still hold, and the ray-probe controller is well tested. EA05-05 adds pushing and riding on top of it instead.
- **Routing scene queries through rapier's broadphase.** `physics/src/query.rs` answers from the World on purpose: queries see scripts' moves since the last step and work on hosts with no `Physics`. PI-17's ball tree made them cheap. A second index costs memory but buys correctness here.
- **A configurable physics tick (120/240 Hz).** No measured game needs it. The 60 Hz fixed step with CCD and G3 interpolation is consistent, and the `ragdoll` extra iterations cover the known instability. Revisit with a vehicle or fast-projectile benchmark.
- **A node-graph VFX editor.** R17 chose a module stack (D6) and is complete. Nothing measured asks for graphs.
- **Cloth, soft bodies and active ragdolls.** Deferred by the roadmap (§8.5, §11.1) until a game needs them. Spring bones belong to Character Studio CO11 and aren't repeated here.
- **Enhanced-Input-style triggers and modifiers (hold, double-tap, chords).** ContextActionService priorities and scripts cover this today, and no project has asked. Revisit if Blocks need it.
- **A second animation system (Control Rig-like graph).** IKControl, FootPlacement, layers, inertialization and motion matching cover the use cases. Extend `Animators` (EA05-06, -07, -12) instead.
- **ECS, Parallel Luau, native script ABI.** Excluded by ADR-0002 and roadmap §9.
- **Lockstep or deterministic simulation.** ADR-0014. EA05-18 asks only for the one cheap fix where generated content already assumes identical results.
