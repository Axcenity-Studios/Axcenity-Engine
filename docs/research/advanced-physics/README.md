# Advanced physics program: AP0 audit and plan

Paul's brief of 2026-12-02 ("Axcenity Engine — Advanced Physics Development Program") asks for water and buoyancy, character locomotion, progressive destruction, force volumes, vehicles, ropes and cloth, active ragdolls and soft bodies, then research on fluids and runtime fracture, in phases AP0 to AP9. This is **AP0**: what the engine has today, verified against the source at `51d15fd` (main, 2026-12-02), the measured baseline, the risks, and a revised plan for AP1 onward with acceptance criteria and budgets. Nothing past AP0 is built; each later phase waits for Paul's approval.

The animation production work of 2026-11-14 also used the names AP1–AP7 ([animation-production.md](../animation-production.md)). In this folder **AP means the physics program**; elsewhere the older AP items keep their meaning.

## 1. In short

- **The engine already has most of the rigid-body foundation the brief assumes**: rapier 0.36 at a fixed 60 Hz with interpolation, welded assemblies, seven joint kinds with motors, servos, winches and breaking, six movers, global wind, collision groups, per-material physical properties, ray-cast cars, passive ragdolls, pre-generated Voronoi fracture, spatial queries with their own index, debug overlays, a headless server that simulates authoritatively, and replication with ownership, server checks and (for characters) prediction. None of it needs replacing.
- **The biggest finding: our vendored rapier 0.36.1 already contains a complete soft-body solver** (`vendor/rapier3d/src/dynamics/soft_body/`, about 25,700 lines): ropes, cloth, tubes and tetrahedral volumes, pinned particles, two-way attachment to rigid bodies, contacts with rigid colliders, shape matching, volume preservation, corotational and Neo-Hookean elasticity, plasticity, tearing, sleeping and a NaN quarantine, solved in the same island as the rigid bodies. It is compiled in and unused. AP6 and AP7 should build on it instead of a new XPBD solver (section 6.6). AP0 measured it at the engine's scale (section 5.4).
- **Genuinely missing**: any physical effect of water (it is GPU-only), swimming, force volumes beyond the global wind, characters pushing or riding dynamic bodies (EA05-05), the movement niceties (coyote time, buffering, acceleration, air control, multiple jumps), traversal (ladders, mantling, ledges), progressive or partial destruction, drivetrains and watercraft, ropes and cloth as Instances, active ragdolls and soft bodies as Instances.
- **Two things in the brief conflict with the code or the policy** and are re-planned (section 7): characters are kinematic ray-probe controllers stepped once a frame (ADR-0007), so swimming and new movement are controller modes rather than physics-solver work; and mobile and VR are deferred by the development policy and being assessed by the AXP thread, so this program keeps costs configurable but claims no platform.
- **Baseline** (section 5): physics is 75% to 90% of the frame on every physics-heavy scene, and it scales with awake bodies and contacts (a 10,000-body pile: 46 ms a step falling, 18 ms at rest, on the cloud container). Our own sync and write-back are under a millisecond. On a server with 8 players, sending the world costs as much as physics once bodies move (4.5 ms on S10k, 11 ms with 4,000 bodies), so destruction and ropes are budgeted on the server's network step too. rapier's soft bodies are stable at our scale: a 64-particle rope is 0.07 ms a step, a 32 × 32 cloth about 2 ms on the container. On the reference desktop (Ryzen 9 9950X3D) S10k's frame is 2.0 ms with 1.4 ms of physics, and the server with 8 players and 4,000 bodies spends 3.7 ms sending against 2.6 ms of physics.
- **Recommendation**: approve AP1 (water and buoyancy) in the shape of section 8.1, starting with one shared, GPU-free water query; and answer the decisions in section 10, the first being what density water has against Plastic's 1.0.

## 2. Method

Read: `CLAUDE.md` and every crate `CLAUDE.md` named in the brief, `docs/development-policy.md`, `docs/architecture/{physics,fracture,frame-loop,networking}.md`, `docs/rendering/{water,wind,cloth}.md`, `docs/benchmarks.md`, the wiki's Physics and Characters pages, ADR-0007, ADR-0014 and ADR-0029, the engineering audit's runtime chapter (`docs/research/engineering-audit/05-runtime.md`, EA05-*), and the source of `physics`, `character`, `anim/ragdoll.rs`, `gameplay/{humanoid,health}.rs`, `net/{motion,ownership,predict}.rs`, `sim/steps.rs`, `core/{class,terrain,weather,enums}.rs`, `scene/terrain_water.rs`, `render/water.rs`, `mesh_edit/fracture.rs` and the vendored rapier. Every claim below names the file it comes from. Measured: the existing harness (`--bench`, stress scenes, `--bench-clients`) and a new set of focused physics scenes (`crates/physics/src/baseline_tests.rs`, ignored tests, section 5.3).

## 3. Capability inventory

Status: **Built** (works and is tested), **Partial** (some of what the brief asks), **Missing**, **Visual only** (drawn, no physics).

| Area | Status | What exists | Where |
|---|---|---|---|
| Rigid bodies | Built | rapier 0.36.1 (vendored, one patch: hooked pairs keep contacts), fixed 60 Hz accumulator ≤ 10 steps a frame, deterministic `BTreeMap` body order, CCD always on, own rayon pool ≤ 12 threads | `physics/src/lib.rs:632-706`, `threads.rs`, `vendor/README.md` |
| Engine-facing API | Built | `physics::api` and crate-root functions in `core` types only; a test keeps rapier out of `api.rs` | `physics/src/api.rs` |
| Sync and write-back | Built | Reads only parts the World's revision log names (PI-17), motion-only re-reads, writes `Position`/`Orientation`/velocities once a frame | `physics/src/sync.rs`, docs/architecture/physics.md |
| Interpolation | Built | G3 blends drawn between steps; never changes simulation | `physics/src/blend.rs` |
| Threading | Built | rapier's `parallel` on physics' own pool; steps sharing a pool take turns (deadlock fix #93) | `physics/src/threads.rs` |
| Assemblies | Built | Welds union-find into one body per assembly, root rule, Massless | `physics/src/assembly.rs` |
| Joints | Built | Hinge, ball socket (real cone, twist), prismatic, cylindrical, spring, rope (winch), rod; motors and servos on hinge/prismatic/cylindrical; breaking by force and torque; breakable welds | `physics/src/joints.rs` |
| Movers | Built | LinearVelocity, AngularVelocity, VectorForce, Torque, AlignPosition, AlignOrientation, learning contact push | `physics/src/movers.rs` |
| Materials | Built | Density, friction, elasticity and weights per Material or `CustomPhysicalProperties`; LinearDrag, AngularDrag, RollingFriction | `core/src/enums.rs:202-218`, `physics/src/{material,drag}.rs` |
| Terrain collision | Built | Heightfield per Terrain, holes, colliding foliage; one friction for every terrain layer (EA05-23) | `physics/src/shapes.rs` |
| Queries | Built | `raycast`, `shapecast` (ball, box, a part's own collider), `parts_in_box/radius/part`, lag-compensated `raycast_rewound`; own ball tree from the World, works with no `Physics` | `physics/src/query.rs`, `ball_tree.rs` |
| Debug views | Built | Collider wireframes; Contacts and Bodies overlays during Play (G15) | `physics/src/debug.rs` |
| Memory report | Built | Bodies, colliders and shape bytes | `physics/src/memory.rs` |
| Character movement | Partial | Kinematic, ray probes from an axis-aligned box: walls at up to three heights, step-up, slopes, ground snap, ceilings, crouch, rides anchored platforms (also turning), seats and VehicleSeats, custom `Movement` modes, landings and fall damage. Instant speed (no acceleration), no coyote time, no buffering, one jump, no air control settings, no pushing, doesn't ride dynamic bodies | `character/src/lib.rs` |
| Character prediction | Built | MP6a: numbered moves, server replays them, rollback; `CharacterState` | `character/src/predict.rs`, `net/src/predict.rs`, ADR-0029 |
| Server checks | Built | Speed, jump, walls, flight, teleport; owned parts too fast or through walls | `net/src/{ownership,movement}.rs` |
| Swimming | Missing | `Humanoid` state `Swimming` is "reserved for water, which there isn't yet"; the default state machine already has `Swim`, `SwimIdle`, `ClimbUp`, `Slide`, `HighJump`, `Roll` and `Push` takes | `gameplay/src/humanoid.rs:72-73`, `project/src/default_humanoid.rs:146-200` |
| Water | Visual only | Terrain flooding (`Water`, `WaterLevel`, waves), painted terrain water (`TerrainData::water`, per-cell levels, saved as `water.png`), water material on any Part (`render::Water`); waves are Gerstner waves computed only in `water.wgsl` | `core/src/class.rs:2674-2687`, `core/src/terrain.rs:33-48`, `scene/src/terrain_water.rs`, `docs/rendering/water.md` |
| Buoyancy | Missing | Nothing in physics reads water | searched `buoy`, `water` in `physics` |
| Wind | Partial | `Workspace.GlobalWind` pushes `WindAffected` parts (drag × face area); plants, particles, rain and clouds read the same wind; no local wind | `physics/src/lib.rs` (`blow`), `docs/rendering/wind.md` |
| Zones | Partial | `DamageZone`, `ReverbZone`, `GraphicsVolume`, `WeatherVolume` are Part classes (shape, size, `Priority`, `BlendDistance`); none applies forces | `core/src/class.rs:912-930`, `core/src/weather.rs:281-370`, `gameplay/src/health.rs:280-310` |
| Force volumes | Missing | No gravity, wind, radial, vortex, conveyor or launch volumes | searched |
| Destruction | Partial | Fracture: Generate cuts Voronoi pieces into `<name>.fracture.glb` (seeded, Uniform/Impact patterns, interior faces), the part shatters whole on impact over `Threshold` or `Shatter()`, every piece becomes a dynamic MeshPart, debris fades after `DebrisLifetime`; breakable joints and welds | `mesh_edit/src/fracture.rs`, `physics/src/fracture.rs`, `docs/architecture/fracture.md` |
| Progressive / partial destruction | Missing | No damage accumulation, no piece connectivity, no partial release, no structural support | — |
| Vehicles | Partial | VehicleSeat + VehicleWheels on rapier's ray-cast vehicle: torque per driven wheel, steering, brakes, hand brake, suspension, wheel friction; stable fixes for rapier's controller; driven on the owner's device with server checks | `physics/src/vehicles.rs`, `core/src/class.rs:2575-2600,3005-3033` |
| Drivetrain, gears, watercraft, aircraft | Missing | — | — |
| Ragdolls | Built (passive) | Capsule bodies per main bone, ball sockets and hinges from a preset, +16 solver iterations, blends back to animation | `anim/src/ragdoll.rs`, `physics/src/joints.rs` |
| Active ragdolls | Missing | Ball sockets have no motor; no animation-driven joint targets | `physics/src/joints.rs:538-560` |
| Ropes (simulated) | Missing as Instances | `RopeConstraint` is a distance limit (with a winch), not a flexible rope | `physics/src/joints.rs:574-590` |
| Cloth, soft bodies | Missing as Instances; **solver present in rapier** | rapier 0.36.1's soft bodies: `SoftBodyBuilder::{rope, cloth, cloth_tube, cuboid, volumetric, volumetric_skinned, ...}`, pinning, `attach_particle` to rigid bodies, per-particle impulses, tearing, plasticity, sleeping; `Shading::Cloth` in the renderer is fabric shading, not simulation | `vendor/rapier3d/src/dynamics/soft_body/`, `docs/rendering/cloth.md` |
| Headless server physics | Built | `axcenity-server` steps physics at its own 1/60 s; no GPU, window or audio | `server/CLAUDE.md`, `sim/src/golden.rs` |
| Replication of physics | Built | Motion (quantized, budgeted 24 kB/s per player, nearest and most-moved first, exact once settled), ownership (own character, `SetNetworkOwner`, the driven car), late join by snapshot | `net/src/{motion,ownership,replicate}.rs` |
| Scripting | Built | Impulses, forces, mass, physical properties, `Shatter`, queries (`Raycast`, `Spherecast`, `Blockcast`, `Shapecast`, `GetPartsInPart`, `GetPartBoundsIn*`); Blocks have a push block | `script/src/{physical,query}.rs`, `blocks-runtime` |
| Samples | Partial | `physics`, `movers`, `joints`, `welds`, `vehicle`, `destruction`, `water` (visual pool), `seat`, `character`, `touched` | `crates/samples/projects/` |
| Benchmarks | Built | S10k, crowd (2,000 bodies), streaming world, stress `bodies` 1k/4k/10k, `--bench-clients`, reports and `axcenity-bench-check` | `docs/benchmarks.md` |

## 4. Gap analysis by phase

Each row is the brief's item against the code. **Reuse** means the item is built by extending what is named, not by a new system.

### AP1 water and buoyancy

| Brief item | Today | Verdict |
|---|---|---|
| Shared water query (flooded, painted, volumes, level, depth, submersion, density, currents, waves) | Water data exists only as properties and `TerrainData::water`; nothing answers "is this point under water" | Missing. One function in `physics` over the World, no GPU, like the queries (section 8.1) |
| Works without a renderer | Waves are only in `water.wgsl` | Needs a CPU port of the first four Gerstner waves, kept equal to the shader by a test (as `WeatherVolumeBox::inside` is kept equal to `lighting.wgsl`) |
| No duplicated terrain water data | Flood level is two properties; painted levels are already per sample | Read in place; nothing copied |
| `WaterVolume` | A Part with a water material already draws as water (`docs/rendering/water.md`, "Making water") | New Part class, `is_part` like `DamageZone`, drawn with the water material by default |
| Rigid-body buoyancy, drag, currents, sleeping | rapier has no fluids; `movers` and `blow` already add per-step forces before the step and reset them | Reuse the force pass: a `buoyancy` module beside `movers` |
| Welded assemblies once | Assemblies are one body | Forces per collider into the one body: no duplication by construction |
| Swimming | `Swimming` state reserved; `Swim` and `SwimIdle` takes exist | New built-in controller mode, chosen from the water query |
| Effects (splashes, ripples, wakes) | Particles exist; water draws no interaction | Events from physics/characters, effects in `scene`; no effect on simulation |
| Terrain Studio water tools | Flood properties and the Water brush exist | Extend with the physical properties |

### AP2 characters

| Brief item | Today | Verdict |
|---|---|---|
| Capsule queries | `shapecast` casts a ball, a box or a part's collider | Add a capsule to `CastShape`; an optional sweep mode in the existing controller |
| Sliding, corners, stairs, slopes, ceilings, ground snap | Built with rays (`walls`, `can_step`, `ground`, `fly`) | Keep; the sweep mode fixes corner snags and thin geometry between rays |
| Penetration recovery, narrow passages, high speed | Slices of ≤ 0.5 units (`MAX_SLICE`) catch most; rays between heights can miss thin rails | Sweep mode |
| Moving and rotating platforms | Anchored platforms ridden with turn (Phase 73); dynamic ones not | EA05-05 (c) |
| Pushing dynamic bodies | Characters are anchored before each step; crates act as walls | EA05-05 (a, b) |
| Coyote, buffering, variable jump, multi-jump, acceleration, air control, sprint, slide, friction, terminal speed | Instant walk speed, one jump of `JumpHeight`, Run is sprint | New controller properties, defaults that keep today's behaviour |
| Ladders, climbing, mantle, vault, wall jump, ledge, steep slides | None; `ClimbUp`, `Slide` takes exist | New explicit modes |
| Presets | None | A preset writes the shared properties (one controller) |
| Prediction of new state | `CharacterState` has feet, facing, rising, grounded, airborne, crouched | Extend `CharacterState` and the server's checks; `PROTOCOL_VERSION` rises with new class defaults |

### AP3 destruction

| Brief item | Today | Verdict |
|---|---|---|
| Damage accumulation, resistance, thresholds, events | One `Threshold` speed: over it, the whole part shatters | Add `Health`-like damage to `Fracture`; keep the threshold mode as is |
| Partial release, intact remainder, grouped intact pieces | All pieces become separate dynamic MeshParts at once | Pieces of one connected, intact group become one welded assembly (one rapier body) |
| Connectivity graph, supports, collapse | Not stored; Voronoi neighbours are implied by the bisector cuts | Compute at Generate and save beside the `.fracture.glb` |
| Materials | `InteriorMaterial`; physical properties copied to pieces | Destruction profiles as data |
| Budgets, pooling, cleanup | `DebrisLifetime` fades and destroys | Budgets per step and per world |
| Authority, late join | Shatter runs on the server; pieces are Instances replicated and in the snapshot | Keep; reduce what is sent (section 9) |
| Authoring | Generate in Properties, one undo step | Add preview, supports, connection view |

### AP4 environment

| Brief item | Today | Verdict |
|---|---|---|
| Volume membership | Zones are sensor Parts (CanCollide off) already inside rapier; `DamageZone` asks `parts_in_part` per zone per frame | Read rapier's intersection pairs for bodies (no world scan); characters ask a point query (they are anchored, and fixed-against-fixed pairs aren't tested) |
| Gravity, wind, force, radial, vortex, conveyor, jump pad, magnet | Global gravity and wind; movers per part | One `ForceVolume` Part class with a `ForceType`; conveyors through the contact hook's tangent velocity; local wind adds to `GlobalWind` in `blow` |
| Arbitrary gravity direction for characters | Characters fall along −Y only | Strength and sign only in AP4; direction stays out until the controller, camera and animation support it (the brief's own caveat) |

### AP5 vehicles

| Brief item | Today | Verdict |
|---|---|---|
| FWD/RWD/AWD | `Driven` per wheel | Built in effect; presets name it |
| Torque curves, gears, transmissions, differential, TCS, ABS | Constant `Torque` × mass, `MaxSpeed` taper | New drivetrain model in `vehicles.rs` feeding rapier's engine force per wheel |
| Surface grip | One `Friction` per wheel | Multiply by the ground collider's friction (hit's part material; terrain via EA05-23) |
| Centre of mass, damage, detachable wheels | Mass from colliders; Massless | Centre-of-mass offset property; wheel detach via breakable weld of `WheelPart` |
| Watercraft, hovercraft, aircraft, helicopters, motorcycles, tracks | None | After AP1/AP4: buoyant hull + thrust + rudder; aero surfaces as a mover kind |

### AP6 ropes and cloth, AP7 ragdolls and soft bodies

| Brief item | Today | Verdict |
|---|---|---|
| XPBD evaluation | rapier's soft bodies are a projected Gauss-Seidel constraint solver (optionally implicit FEM, feature `fem`) coupled with rigid bodies in the same islands | Evaluate rapier's first; write our own only if it fails the AP6.1 gates |
| Ropes (pinned, attached, stretch, bend, damping, wind, collision, two-way) | `SoftBodyBuilder::rope`, `pinned_particles`, `attach_particle`, `bend_edges`, `linear_damping`, `apply_particle_impulse`, wire collision | Reuse; a `Rope` Instance; `RopeConstraint` unchanged |
| Cloth (flags, curtains, capes) | `SoftBodyBuilder::cloth`, `self_contacts`, `tear_strain` | Reuse; a `Cloth` Instance; capes need character colliders (later) |
| Active ragdolls | Passive ragdoll only | rapier joint motors on the ball socket's angular axes driven to the animated pose |
| Soft bodies (jelly, rubber, cushions) | `SoftBodyBuilder::{cuboid, volumetric, volumetric_skinned}`, shape matching, volume preservation | Reuse; a `SoftBody` setting on a MeshPart |
| Render mesh deformation | Characters are posed on the GPU (CO8); no per-frame CPU vertex stream for arbitrary meshes | New: upload particle positions per frame (rope/cloth) or skin a mesh to particles (`volumetric_skinned`) |

### AP8 and AP9

Research only, as the brief says. rapier has no fluid solver; runtime fracture would reuse `mesh_edit`'s `voronoi_pieces` off the main thread (it runs per Generate today in milliseconds for 12 pieces; to be measured at AP9).

## 5. Performance baseline

### 5.1 Hardware and build

| Machine | CPU | Memory | OS | Build |
|---|---|---|---|---|
| Cloud container | 4 vCPU Xeon (about 2.5× slower than the desktop by earlier runs) | 15 GB | Linux 6.18 | `51d15fd`, `cargo build --release` (optimized + debuginfo), Rust 1.97.0 |
| Fedora desktop (the reference) | AMD Ryzen 9 9950X3D, 16 cores / 32 threads, governor `performance` | 60 GB | Fedora 45, kernel 7.3.6 | `51d15fd` plus the ignored `ap0_` tests (`1ee96a5`), same build, in a separate worktree |

Desktop conditions (2026-12-02, 21:50 local): an idle Windows VM stayed resident (16 GB, not among the top 20 processes by CPU); load 0.7 at the start, 98.8% idle. Methodology: each host's `--bench 600` (60-frame warm-up, 600 frames at a fixed 1/60 s of game time each), two rounds, the median of each run reported; the container varies ±20% between sessions, so it is for shape, and later phases compare on the same machine back to back.

### 5.2 Whole-engine scenes

| Scene (cloud, rounds 1 / 2) | Frame p50 ms | Frame p99 ms | Physics ms | Characters ms | Network send ms | 1% low fps | 0.1% low fps | Peak memory MB |
|---|---|---|---|---|---|---|---|---|
| S10k, test runner (10,000 parts, 1,000 moving) | 6.20 / 7.00 | 12.1 / 13.6 | 4.76 / 5.27 | 0.49 / 0.58 | – | 66 / 61 | 41 / 47 | 227 |
| S10k, headless server | 6.07 / 6.98 | 12.8 / 14.0 | 5.13 / 5.57 | – | 0.19 / 0.23 | 53 / 62 | 35 / 56 | 186 |
| S10k, server + 8 clients | 11.32 / 11.64 | 20.3 / 20.9 | 5.55 / 6.06 | – | 4.54 / 4.56 | 45 / 43 | 39 / 38 | 243 |
| Crowd (200 animated characters, 2,000 bodies) | 9.04 / 9.46 | 15.1 / 17.3 | 7.39 / 7.60 | 0.02 / 0.02 | – | 64 / 51 | 62 / 42 | 80 |
| Bodies low (1,000) | 2.19 / 2.19 | 4.3 / 4.8 | 1.99 / 2.01 | 0.16 / 0.15 | – | 210 / 196 | 171 / 169 | 45 |
| Bodies mainstream (4,000) | 11.33 / 14.15 | 23.9 / 29.0 | 9.80 / 12.70 | 0.90 / 1.63 | – | 39 / 31 | 36 / 28 | 120 |
| Bodies high (10,000) | 36.01 / 38.41 | 66.3 / 71.9 | 30.07 / 31.10 | 3.40 / 3.94 | – | 14 / 13 | 13 / 12 | 289 |
| Bodies mainstream, server + 8 clients | 22.26 / 24.78 | 42.9 / 49.3 | 10.27 / 11.51 | – | 10.82 / 11.59 | 21 / 15 | 19 / 7 | 136 |

The same on the desktop:

| Scene (desktop, rounds 1 / 2) | Frame p50 ms | Frame p99 ms | Physics ms | Characters ms | Network send ms | 1% low fps | 0.1% low fps | Peak memory MB |
|---|---|---|---|---|---|---|---|---|
| S10k, test runner | 2.02 / 1.98 | 3.96 / 3.94 | 1.43 / 1.39 | 0.17 / 0.16 | – | 233 / 232 | 212 / 196 | 227 |
| S10k, headless server | 1.95 / 1.74 | 3.45 / 3.44 | 1.55 / 1.35 | – | 0.05 / 0.05 | 274 / 268 | 247 / 258 | 186 |
| S10k, server + 8 clients | 3.15 / 3.23 | 5.23 / 5.08 | 1.38 / 1.45 | – | 1.36 / 1.37 | 180 / 186 | 173 / 177 | 244 |
| Crowd | 2.18 / 2.24 | 3.27 / 3.43 | 1.56 / 1.62 | 0.00 / 0.00 | – | 272 / 271 | 208 / 251 | 84 |
| Bodies low (1,000) | 0.82 / 0.74 | 1.30 / 1.38 | 0.64 / 0.56 | 0.06 / 0.06 | – | 663 / 654 | 564 / 573 | 46 |
| Bodies mainstream (4,000) | 3.42 / 3.27 | 5.90 / 5.47 | 2.54 / 2.53 | 0.36 / 0.32 | – | 165 / 174 | 161 / 162 | 122 |
| Bodies high (10,000) | 12.13 / 11.93 | 18.8 / 18.7 | 9.63 / 9.66 | 1.38 / 1.36 | – | 52 / 53 | 51 / 51 | 289 |
| Bodies mainstream, server + 8 clients | 7.46 / 7.46 | 9.86 / 10.02 | 2.62 / 2.64 | – | 3.65 / 3.71 | 99 / 97 | 95 / 93 | 136 |

Traffic with 8 players, all channels, at the bench's 1/60 s a frame: S10k 5.45 kB a frame to all (snapshot 1.02 MB, all in after 19 frames), bodies mainstream 14.9 kB (snapshot 486 kB, 10 frames); the desktop's clients read for 0.02 to 0.035 ms a frame. Each run is 600 frames, so a 0.1% low is about the single worst frame: indicative only.

### 5.3 Focused physics scenes

`cargo test --release -p axcenity-physics -- --ignored --nocapture --test-threads 1 ap0_` (`crates/physics/src/baseline_tests.rs`): each scene times `Physics::step` alone, one fixed step a frame.

| Scene (cloud, one run) | Step median ms | Step p99 ms | Worst ms | Awake / asleep | Contact pairs | rapier memory |
|---|---|---|---|---|---|---|
| Pile of 1,000 (2-unit blocks, every fifth a ball), falling | 3.29 | 6.17 | 23.2 (first step 5.6) | 924 / 76 | 4,882 | 0.7 MB |
| Same pile at rest after 20 s | 2.97 | 4.74 | 8.6 | 44 / 956 | 4,876 | 0.7 MB |
| Pile of 4,000, falling | 17.39 | 32.0 | 38.5 (first step 20.9) | 3,859 / 141 | 26,986 | 2.8 MB |
| Same pile at rest | 13.46 | 24.7 | 37.8 | 77 / 3,923 | 26,968 | 2.8 MB |
| Pile of 10,000, falling | 46.36 | 71.4 | 78.4 (first step 62.6) | 9,777 / 223 | 74,804 | 7.0 MB |
| Same pile at rest | 17.58 | 28.5 | 37.1 | 130 / 9,870 | 74,766 | 7.0 MB |
| 100 chains × 20 ball sockets (2,000 joints), swinging | 8.74 | 18.8 | 21.3 | 2,000 / 0 | 2,245 | 1.5 MB |
| 500 welded assemblies of 4 parts, resting | 2.97 | 6.8 | 8.7 (first step 11.9) | 0 / 500 | 2,000 | 0.7 MB |
| 32 cars driving (Throttle 1, Steer 0.3) | 1.28 | 2.8 | 5.1 | 32 / 0 | 0 | 0.1 MB |

Queries over a 100 × 100 grid of 10,000 anchored parts (each the mean of thousands of calls, `api.rs`'s `raycast`, `shapecast`, `parts_in_*`): raycast straight down 40 units **3.8 µs**; raycast across the grid 60 units **21.1 µs**; spherecast radius 1 down **8.7 µs**; `parts_in_radius` radius 8 **50.2 µs**; `parts_in_box` 16 units **64.4 µs**. A buoyancy or volume pass that asked one query per body would cost 1,000 × 4 µs = 4 ms; section 8.1 avoids that by using rapier's own sensor pairs.

On the desktop (one run; the falling 1,000 pile, the downward raycast and the rope weren't in the run's report):

| Scene (desktop) | Step median ms | Step p99 ms | Worst ms |
|---|---|---|---|
| Pile of 1,000 at rest | 1.13 | 1.33 | 1.40 |
| Pile of 4,000, falling | 6.43 | 8.74 | 9.99 (first step 10.0) |
| Same pile at rest | 5.88 | 6.58 | 6.92 |
| Pile of 10,000, falling | 18.63 | 23.4 | 23.8 (first step 31.3) |
| Same pile at rest | 8.13 | 10.5 | 11.4 |
| 2,000 ball sockets | 2.77 | 4.60 | 4.91 |
| 500 welded assemblies of 4 | 1.25 | 2.52 | 3.03 (first step 5.8) |
| 32 cars driving | 0.55 | 0.67 | 0.71 |

Desktop queries: raycast across 60 units **7.9 µs**, spherecast **4.3 µs**, `parts_in_radius` **21.3 µs**, `parts_in_box` **23.9 µs**.

### 5.4 rapier's soft bodies at the engine's scale

Each in a plain rapier `PhysicsWorld` (gravity −196.2, the engine's), 600 steps of 1/60 s, on the cloud container, one thread (`ap0_rapier_soft_bodies`). Every particle stayed finite in every case.

| Soft body | Particles | Build ms | Step median ms | Step p99 ms | Worst ms |
|---|---|---|---|---|---|
| Rope, 20 units, one end pinned | 64 | 0.06 | 0.068 | 0.17 | 0.54 |
| Cloth 10 × 10 units, top row pinned | 32 × 32 = 1,024 | 1.26 | 1.94 | 3.37 | 5.76 |
| Cloth 10 × 10 units, top row pinned | 64 × 64 = 4,096 | 5.29 | 5.94 | 13.8 | 21.8 |
| Jelly cube 4 units, dropped on a floor | 6 × 6 × 6 = 216 | 0.54 | 0.003 (asleep) | 4.04 | 8.19 |
| *Desktop:* cloth 32 × 32 | 1,024 | 0.73 | 1.01 | 1.42 | 3.07 |
| *Desktop:* cloth 64 × 64 | 4,096 | 3.28 | 3.03 | 4.26 | 9.87 |
| *Desktop:* jelly cube | 216 | 0.34 | 0.002 (asleep) | 1.69 | 1.91 |

So a rope is nearly free, a 32 × 32 cloth is about a cape's worth at ~2 ms on the container and 1.0 ms on the desktop (one thread: rapier's soft bodies gain less from cores than its rigid bodies), and a 64 × 64 cloth at 3 ms on the desktop is too dear for a default. The jelly cube's p99 is while it moves; it sleeps once it settles, as rigid bodies do. These are rapier's defaults (no tuning, no self contacts); AP6.1 measures tuned settings on the desktop.

### 5.5 What the numbers say

- **Physics is the frame on every physics-heavy scene**: 75% of S10k's frame on the test runner and 85% to 90% on the bodies levels. It scales with *awake* bodies and contacts: the 10,000 pile costs 46 ms while falling and 18 ms at rest, the rest being rapier's broad and narrow phase over 75,000 resting contact pairs. Anything AP1–AP7 adds should keep bodies asleep when nothing acts on them: buoyancy wakes only bodies in water that aren't floating still, volumes only bodies inside an enabled volume.
- **Our own work is small next to rapier's**: the 500 resting welded assemblies (all asleep) still cost 3 ms because they rest on one floor in one island; the cars' controller is 1.3 ms for 32. The engine-side passes (wind, movers, sync, write-back) are under a millisecond in every scene, as `docs/benchmarks.md` found for M3/PI-17.
- **Joints are the dearest per object**: 2,000 ball sockets cost about as much as 4,000 free blocks at rest. Ropes as joint chains would cost ~4 µs a link here; rapier's soft rope is ~1 µs a particle, which is why AP6 ropes use soft bodies.
- **The server's network send costs as much as physics once bodies move**: 4.5 ms with 8 players on S10k and 11 ms on bodies mainstream (4,000 bodies), against 0.2 ms with none. That is the cost of comparing and packing motion and changes for each player (`net/src/replicate.rs`, `motion.rs`). Progressive destruction (AP3) and replicated ropes (AP6) add moving parts, so their acceptance criteria include the server's Network send step, not only Physics, and a heavy-scene server tick budget (section 8.8). The measured traffic was 5.4 kB a frame to all 8 players on S10k and 16.6 kB on bodies mainstream (all channels, at the bench's fixed 1/60 s a frame); the per-player motion budget is 24 kB/s.
- **Characters** are 0.5 ms on S10k (the test runner's own character and 20 animated ones, plus 10 agents in their own step) and not a bottleneck; on the bodies levels the step grows with the pile (0.2 to 3.9 ms), because the character's ray probes meet more moving parts. AP2's criteria hold the Characters step per character, measured on S10k.
- **Lows**: 1% lows are about half the median frame rate on every scene, from rapier's island and contact-graph rebuilds when piles wake (the 4,000 pile's worst step is 2.2× its median). New features must not widen that gap; each phase's criteria list p99 next to the median.

## 6. Architecture and dependencies

### 6.1 Where physics sits in the frame

`sim/src/steps.rs` is the one schedule for every host. Characters step in the Input stage once a frame with the frame's time (`characters.step`), scripts run, then `physics.hold` (network-owned bodies held still), `physics.kinematic` (characters anchored), `physics.shatters`, and `physics.step` runs 0 to 10 fixed steps. Inside each fixed step: wind (`blow`), rolling friction, joint drives, movers, vehicles, rapier's step, breaking, wheel placement, touches, shattering, debris ageing. **New per-step forces (buoyancy, volumes) go in that list, after the movers and before the vehicles**, so they are fixed-step and frame-rate independent like everything there. Characters are not fixed-step: new character behaviour (swimming, coyote time, buffering) is time-based in the controller, as falling already is.

### 6.2 Crate boundaries that constrain the plan

- `physics` depends on `core` and `assets` only; never `character`, `nav`, `render` or `scene` (`physics/CLAUDE.md`). The water query and the wave function therefore live in `core` (data and maths) and `physics` (queries), and `scene`/`render` read the same function for drawing.
- `character` may query `physics`; `physics` must not know characters.
- `sim` and `server` must not link `render`, `wgpu`, `winit` or audio (`server/CLAUDE.md`): every physical water and volume computation must be in `core`/`physics`.
- `render` consumes draw data only (`CLAUDE.md` invariants): rope and cloth particles reach it as mesh data from `scene`.
- rapier types stay inside `physics` (`api.rs` test). Soft bodies, like rigid bodies, are owned by `Physics` and written back as Instance data.

### 6.3 Instances, properties and the wire

A new class or property touches `core/src/class.rs` (defaults), `script/src/definitions/docs.rs` (every property documented, a test checks), the Lua definitions (`cargo run -p axcenity-script --bin lua-definitions`), the editor's property groups, and raises `net::PROTOCOL_VERSION` (20 today) because creates carry only non-default properties (`net/CLAUDE.md`). EA01-7 counts this at three to five files per property. Each AP phase therefore batches its properties into as few protocol bumps as possible.

### 6.4 Multiplayer

- The server simulates all unowned bodies; clients draw them from motion updates with a 0.1 s smoothing delay (`net/src/motion.rs`). Anything AP1–AP7 adds to `Physics` runs on the server unchanged, since `Physics` has no GPU dependency.
- A player's own character and the assembly they own (a driven car, `SetNetworkOwner`) are simulated on their device and checked by the server (`ownership.rs`). Buoyancy and volumes run in the same `Physics` on that device, so an owned boat floats the same way there. The server's checks need to learn water (a swimming character is not "flying") and volumes (a launch pad is not cheating).
- Under `CharacterAuthority = "Server"` (MP6a), every new movement state must be in `CharacterState` and replayed identically on both sides.
- Motion is budgeted at 24 kB/s per player, about 750 part updates a second (`MOTION_BUDGET`). Destruction that releases hundreds of pieces at once, and simulated ropes or cloth, can exceed it; see section 9.

### 6.5 Dependencies

No new crates are needed for AP1–AP5: rapier, parry and glam cover the maths. AP6/AP7 need rapier's soft bodies, already compiled (the optional implicit solver is rapier's `fem` feature, off; it pulls nothing new). AP8 would need a decision on GPU compute for cosmetic fluids. The vendored rapier patch must be carried on any upgrade (`vendor/README.md`); the soft-body module is part of the same release.

### 6.6 rapier's soft bodies, assessed

What it has (read from `vendor/rapier3d/src/dynamics/soft_body/` and `solver/soft_constraint/`): particles with masses and radii; structural, bending and dihedral edges; tetrahedral or triangular cells with volume, corotational or Neo-Hookean models; shape matching (rigid-cluster restoring); volume preservation for closed surfaces; `pinned_particles`, per-particle kinematic targets and `attach_particle` to a rigid body (two-way: the attachment is a constraint in the shared solver); contacts with rigid colliders through generated collision meshes, wires for ropes, optional self contacts; tearing by strain or force; plasticity; sleeping per soft body; colour-graph parallel solving; a NaN quarantine that disables a body that blows up. Gaps for us: no wind or aerodynamic drag (we add per-particle impulses before each step, as `blow` does for parts), no rendering (we stream positions to `scene`), no network replication (ours to design), and it is new code in rapier with less field use than the rigid solver, so AP6.1 gates it on measured stability before any Instance is built on it.

## 7. Conflicts with the architecture or policy, and the better approach

1. **"Native swimming in the controllers" and "swept-capsule mode"**: compatible, as long as they stay in the kinematic controller (ADR-0007, and EA05's "deliberately not recommended" list rejects rapier's `KinematicCharacterController` and dynamic-body characters). Swimming is a built-in `Movement` mode; the capsule is an optional collision mode in the same controller, off by default.
2. **"Design for mobile and VR"**: the development policy defers mobile and web and puts desktop first; the AXP thread owns the readiness work. This program keeps every expensive feature optional with quality settings and documents per-feature costs, and claims no platform until AXP says one runs.
3. **Gameplay-relevant physics independent of graphics settings**: already true for rigid bodies. Cosmetic cloth and debris may use distance and quality; anything replicated or authoritative may not. Each Instance gets an explicit `Cosmetic` switch rather than inferring it.
4. **"Do not trust client-authoritative movement"**: player characters under `CharacterAuthority = "Client"` (the default) and owned vehicles are device-simulated with server checks (Phase 66, MP3b). That is the engine's chosen model, not a gap; the new states extend the checks. Server-moved vehicles would be MP6b/MP6c, which are Paul's call.
5. **Arbitrary gravity direction**: not supported for characters until the controller, camera and animation are; AP4 keeps gravity volumes to strength and sign along Y for characters, any direction for bodies.
6. **Cross-machine determinism** is not a goal (ADR-0014). Buoyancy, volumes and soft bodies stay deterministic on one machine (fixed order, no hash-map iteration in force passes).
7. **One friction coefficient** (CP6): tyre grip and terrain materials use the existing friction plus EA05-23's per-layer friction, not a second static coefficient.
8. **Engineering audit overlap**: EA05-05 (pushing and riding), EA05-19 (swimming and buoyancy) and EA05-23 (terrain friction) are routed into AP2, AP1 and AP5 here, with their acceptance numbers kept.

## 8. Revised implementation plan

Each phase is a few PRs to `main`, opened in merge order, each with tests and a benchmark comparison against this baseline. Property names follow the engine's (Axcenity names, `Enabled`, `Priority`, `BlendDistance` as the zone classes have them).

### 8.1 AP1 water and buoyancy

**Architecture.**
- `core::water` (new): the wave function (the first four Gerstner waves and their variation, ported from `water.wgsl`, with a test that holds the two equal at sample points) and `WaterSurface` data.
- `physics::water` (new): `water_at(world, point) -> Option<WaterSample>` (surface Y with or without waves, depth, density, current, linear and angular drag, which body of water) over: flooded Terrains (`Water`, `WaterLevel`, inside the terrain's footprint and over its ground), painted terrain water (`TerrainData::water_at`, bilinear between cells), and `WaterVolume` parts (box, ball or cylinder; top face is the surface). Overlaps resolve by `Priority`, then the higher surface. Bodies of water are cached per frame by revision, like `WorkspaceBounds`, so a query is a short list walk with no world scan.
- `WaterVolume` (new Part class, `is_part`, `CanCollide` off, anchored, drawn as water by default): `FluidDensity`, `LinearDrag`, `AngularDrag`, `Current` (Vector3, units/s), `WavePhysics`, `AllowSwimming`, `BuoyancyEnabled`, `Priority`. The same properties on `Terrain` (water section) for its flood and painted water.
- `physics/src/buoyancy.rs` (new): before each step, after movers, for each awake dynamic body with a collider whose box touches water: a set of sample points per collider shape and size (cached like hulls: analytic for blocks, balls and cylinders, a voxel set from `contains_point` for hulls and meshes, at most 64 a collider), each submerged point adds `FluidDensity × g × its volume` up at that point and drag against `(velocity − current)`. Welded assemblies get one body's sum, so no duplicates. A body with nothing under water costs one box test against the cached water list. Bodies at rest in still water may sleep; a water change wakes those in it.
- Character: a built-in `Swim` mode entered when the water at the chest is deeper than a share of the body (`SwimDepth`), with surface swimming at the waterline, `SwimSpeed`, `SwimVerticalSpeed`, Jump to rise and Crouch to dive, water drag on falls, exits by stepping onto ground. `Humanoid` reports `Swimming`; the default state machine plays `Swim`/`SwimIdle`. `CharacterState` gains swimming; the server's checks allow vertical motion in water. Oxygen and drowning are a `gameplay` system on `Health`, not in the controller.
- Effects: physics and controllers queue water entries and exits (point, speed, size); `scene` turns them into splash particles and ripple decals (cosmetic only, never on the server).
- Editor: the Terrain Studio water section and the Properties of `WaterVolume`; a debug overlay that draws each body's submerged sample points and buoyancy arrows (extends G15).

**Files.** `core/src/{water.rs,class.rs,lib.rs}`, `physics/src/{water.rs,buoyancy.rs,lib.rs,api.rs}`, `character/src/{lib.rs,predict.rs}`, `gameplay/src/humanoid.rs`, `net/src/{movement.rs,ownership.rs,lib.rs}`, `scene/src/{terrain_water.rs,particles.rs}`, `render/src/water.wgsl` (only if the CPU port shows a mismatch), `script/src/definitions/*`, `editor/src/app/terrain/*`, `editor/src/viewport/*`, docs and wiki pages, `crates/samples/projects/aquatic` (Aquatic Playground).

**PRs (merge order).** AP1a water query + `WaterVolume` (no forces); AP1b buoyancy and drag; AP1c CPU waves for `WavePhysics` (moved out of AP1a: with waves off by default (D3) nothing needs them before buoyancy exists, and the port is the largest single piece); AP1d swimming and prediction; AP1e effects and editor; AP1f Aquatic Playground and docs.

**Decided (Paul, 2026-12-02):** D1 water's density 1.0; D2, D3 and D4 as recommended, taken with the plan's approval. **Built:** AP1a ([architecture/water.md](../../architecture/water.md)). Two refinements against the sketch above: a WaterVolume is always a box (any Shape is drawn and filled as its box, so what's drawn and what floats agree), and the drag properties are `FluidDrag`/`FluidAngularDrag`, since `LinearDrag`/`AngularDrag` are already every Part's own. AP1b ([architecture/water.md](../../architecture/water.md), "Buoyancy and drag"), refined against the sketch: at most 27 points a collider, from one grid over its box kept where `contains_local_point` says (blocks, balls, cylinders and hulls alike, no per-shape code); drag acts at each point under (`WATER_DRAG` 6 a second at `FluidDrag` 1, solved implicitly), so it damps tilting as well as bobbing, where a body-wide drag left floats bobbing for many seconds; and the wake on a water change is only for bodies in the water's bounds before or after. Measured in the cloud container (release, `ap1b_floating_parts`): 200 parts bobbing 0.21 ms of buoyancy a frame, 1,000 parts 0.92 ms, both under the desktop budget before the desktop run; at rest everything sleeps and buoyancy is 0.003 / 0.034 ms. Without water nothing changes: the AP0 pile (1,000, 4,000 and 10,000 blocks), three rounds before and after alternated, ends with the same bodies awake and asleep and the same contact pairs, and the 10,000-block falling medians (42.2, 42.8, 42.6 ms before; 40.8, 43.8, 40.6 after) differ by less than the container's noise; with no water a step costs one check, so the desktop S10k needs no re-run for this PR. AP1c ("Waves" in the same file): the shader's four corner waves on the CPU (`core::water::waves`), checked on the GPU at 1,000 points (largest difference 0.006 units, lavapipe in the cloud container: the plan's GPU test, met); floats ride them within 0.003 units of the surface. The plan didn't say whose clock the waves run on: every device drew them on its own until now, so two players saw different waves. They now run on `World::game_clock`, which the frame loop moves on and `net` sets to the server's (on a player's device, `DELAY` behind, the moment its parts are shown at); the player and editor Play draw with it. AP1d ("Swimming" in the same file), refined against the sketch: swimming is a state of the controller (`Controllers::swimming`, in `CharacterState`), not a `Movement` name, so a script's `Movement` stays as it set it and prediction needs one more bit; Jump at the surface leaps out as from the ground, so a pool's edge can be climbed out of, not only a bank; a fall into deep water is slowed harder the faster it comes (stopping a 30-unit fall in 10 units of water) and is never a landing. The acceptance line is met in tests: walks in, Swimming, dives with Crouch, surfaces with Jump, walks out up a bank (`character/src/tests/swim.rs`, `player`'s `humanoid_tests.rs`), and the same under `--emulate 75,10,2` with `CharacterAuthority` Client and Server: no flags, no corrections, device and server within 0.05 (`net/src/swim_tests.rs`). The server's checks count a root in swimmable water as standing. AP1e ("Splashes, the Water overlay and the Terrain Studio" in the same file): splashes are seen from how parts move (`World::revised_since`), not from physics contacts, so a character, a part moved by physics and one smoothed by the network splash alike, and the server, which draws nothing, does no work for them; they're cosmetic and per device. The overlay reads the buoyancy points through the physics debug view without changing anything (a test checks the pushes add to the weight at rest). Wakes behind moving things are left for later. AP1f: the Aquatic Playground sample (`crates/samples/projects/aquatic`, "Aquatic Playground" in the same file), checked headless by `player`'s `aquatic_tests.rs`; its look and swimming in it by hand are on the desktop list.

**Acceptance criteria.**
- `water_at` agrees with what is drawn: the CPU waves within 0.01 units of the shader's at 1,000 sample points (GPU test); flooded and painted water give the same depth to 0.01 units at the same place.
- A density-0.5 block in density-1 water settles with 50 ± 5% of its height submerged within 3 s and its vertical speed under 0.05 units/s after 5 s; a density-2 block sinks to the bottom; a density-1.0 block is within 5% of neutral (EA05-19's numbers, tightened).
- A 4-part welded raft receives the same total buoyancy as the same shape in one part (within 1%).
- A boat loaded on one side lists toward it, and one loaded past its righting moment capsizes.
- A character walks in, reaches `Swimming` in water deeper than its chest, can surface with Jump and dive with Crouch, and walks out onto a bank; same results with `CharacterAuthority` Client and Server under 150 ms round trip and 2% loss (`--emulate 75,10,2`).
- `axcenity-server` floats the same block to within 0.01 units of the player's run.
- S10k and the stress `bodies` scenes (no water) within 3% of this baseline; a new stress level "floating 200/1,000 bodies" costs ≤ 0.3 / 1.5 ms of physics on the desktop.

### 8.2 AP2 characters

- **AP2a** EA05-05: characters push unanchored parts (`PushForce`, impulse along the hit normal) and ride dynamic bodies (`Footing` uses the body's velocity); characters become rapier kinematic bodies for contact velocity instead of teleported fixed ones (behind a test that old worlds keep their results).
- **Built, AP2a riding** ([architecture/splines.md](../../architecture/splines.md), Riding), refined against the sketch: characters stay the kinematic controllers they are (ADR-0007) and their parts stay fixed bodies. What stalled a physics lift was its body meeting feet that never give way, so for the frames a character stands on an unanchored part, rapier's pair filter leaves out the contacts between its parts and that part's body (`physics/src/riders.rs`, only on riders' colliders, so old worlds run no new hook), and `Footing` follows the part as it follows an anchored one, plus one step ahead by its velocity. That needs no kinematic-body switch and no old-worlds test of it. Tests: a physics lift at 4 units a second carries a character up 12 units with its feet within 0.1 of the top (without the filter the lift doesn't move), a sliding platform carries it and it walks off, and a platform at 30 units a second under `--emulate 75,10,2` with either `CharacterAuthority` gives no flags, no corrections and device and server within 0.1 (`net/src/riding_tests.rs`). **Built, AP2a pushing** ([scripting/api-character.md](../../scripting/api-character.md), Pushing): `PushForce` on both controllers, 0 by default so existing games keep their walls (protocol 32). The sketch's impulse along the hit normal is a change of the assembly's velocity, `PushForce` × dt ÷ mass along the face met, capped at the character's approach speed so a crate never outruns its pusher; a low loose part is pushed rather than stepped onto. Under `CharacterAuthority` "Client" the device holds the parts still, so it sends its pushes in its `Owned` packet and the server makes them within the same limits plus 15%. Acceptance: a 1 × 1 × 1 Plastic crate goes 14 units in a second at `WalkSpeed` 16 with `PushForce` 1500 (≥ 2 asked), a mass of 1,000 moves 0.00002, and a 2 × 2 × 2 crate is pushed 18 units over the network under `--emulate 75,10,2` with either authority, with no flags or corrections.
- **Built, AP2b** ([scripting/api-character.md](../../scripting/api-character.md), Movement feel): all nine settings, each default today's movement (the 67 earlier character tests, the MP6a prediction tests and every net test pass unchanged). `AirControl` is a share of the ground's steering per sixtieth of a second, so it's frame-rate independent; `GroundFriction` scales acceleration by the ground part's friction against Plastic's. The movement state goes in `CharacterState::feel` and `Moved` (protocol 33), and the server's rise and air checks allow `MaxJumps` and `CoyoteTime` (the network test fails without that). Acceptance: coyote 100 ms and buffer 150 ms within one frame at 30, 60 and 144 fps; every setting on under `--emulate 75,10,2` with either authority, no corrections (none above 0.5 asked) and no flags.
- **AP2b** movement feel: `Acceleration`, `Deceleration`, `AirControl`, `CoyoteTime`, `JumpBuffer`, `MaxJumps`, `JumpCutoff` (variable height), `TerminalVelocity`, `GroundFriction`; every default reproduces today (0 or off), presets fill them.
- **AP2c** optional sweep collision: `CastShape::Capsule`; `CollisionMode = "Rays" | "Capsule"` (Rays default); corner, thin-rail and high-speed tests both ways.
- **Built, AP2c** ([scripting/api-character.md](../../scripting/api-character.md), Collision mode), refined against the sketch: the swept shape is an upright cylinder (`CastShape::Cylinder`), not a capsule, so the mode is `CollisionMode = "Rays" | "Sweep"`. The rays sample the band from just over the step limit to the head, and a cylinder over that band is exactly the body they stand for; a capsule's rounded ends would leave the band's rim uncovered, or reach below the step limit and stop at steps. The sweep runs before the rays (which still run), slides along up to three walls and leaves walkable faces to the feet. Protocol 34 (a new class default). Acceptance: the 75 earlier character tests and every net test pass unchanged; both ways, a 90° corner and a 45° wall are never stuck and 600 units a second or a one-second step never pass a 0.2-unit wall; only Sweep stops a 0.2-unit rail between the rays and a pillar beside the walk line; under `--emulate 75,10,2` with either authority a sweeping character goes round a pillar the rays pass (nearest 2.05 against 0.61) with no flags or corrections.
- **AP2d** traversal: `Ladder` (a Part class or a tag), wall climb, mantle and vault, ledge grab, wall jump, steep-slope slide, each an explicit mode with its own properties and takes.
- **Built, AP2d part 1: ladders and wall climbing** ([scripting/api-character.md](../../scripting/api-character.md), Climbing). A ladder is the tag `"Ladder"` on a part or a Model around it, not a class, so any shape (a plank, a truss, a mesh) can be one. `ClimbSpeed` (8; 0 never climbs) and `WallClimb` (false: only ladders) on both controllers. Grabbed by pushing into it at 60° or less as high as the body's middle; up and down by how hard it's pushed toward or away, along it to its edge, over the top by a step no longer than the grab's reach (0.4), down to stand; Jump leaps off at half a jump, Crouch lets go, 0.3 s before it grabs again. Not landings, except the fall after letting go. The Avatar state `Climbing` plays a `Climb` take where the state machine has one. Prediction: `CharacterState::climb` (the held face's direction and the regrab time) in `Moved` (flag 64). Server: `movement::clings` holds up a root beside a ladder (or a `WallClimb` wall) and lets it climb at `ClimbSpeed`; a plain wall still flags a hovering client. Cost (release, 200 walkers among 400 pillars, six alternating runs): 5.57 ms a step against #741's 5.56 with no ladder in the game, since nothing is looked for then; with one ladder anywhere every walking character casts one more ray, 6.1 ms (+9%, only in games with ladders or `WallClimb`). Protocol 35. Acceptance: the 79 earlier character tests and every net test pass unchanged; 13 climbing tests; under `--emulate 75,10,2` with either authority a 12-unit ladder (over the 10.8 a jump reaches) is climbed and dropped off with no flags, corrections or snaps. Part 2 is mantle, vault and ledge grab; part 3 wall jump and steep-slope slide.
- **Built, AP2d part 2: mantle, vault and ledge grab** ([scripting/api-character.md](../../scripting/api-character.md), Climbing). Both off by default: `MantleHeight` (0) and `LedgeGrab` (false). They're holds like a climb (`climb::Hold` with a `HoldKind`: Climb, Hang, Mantle, and a ledge's top), so prediction (`Moved` gains the kind and the top) and the server's allowance cover them the same way. A mantle rises at `ClimbSpeed` to the top found by a ray down just behind the face, with room for the body checked above it, then steps over by the grab's reach; over a wall too thin to stand on, the walk goes on off its far side (the vault is that, not a separate move). A hang puts the head at the top; a quarter of a second passes before a push toward the wall pulls up (Jump at once), so the grab's own push doesn't climb straight over; sideways it follows the ledge (its top within 0.3) to its end. The server holds up a character with either setting only beside a ledge whose top is within its height of its root, so hovering by a plain wall is still flagged. Protocol 36. Acceptance: the 92 earlier character tests and every net test pass unchanged; 8 new character tests; under `--emulate 75,10,2` with either authority a 3.5 box is mantled and a 12-high wall (over a jump) is jumped at, hung from and pulled up onto with no flags, corrections or snaps.
- **Built, AP2d part 3: wall jump and steep-slope slide** ([scripting/api-character.md](../../scripting/api-character.md), Climbing). Both off by default: `WallJump` (false) and `SlopeSlide` (false). A wall jump (`wall_jump.rs`) is Jump pressed in the air within 0.4 of an upright wall: a ground jump's launch, a kick away from the wall at the walk speed that fades in about half a second, and the walk plus the kick cut to the walk speed, so the server's across budget is untouched; it counts as the first jump again for `MaxJumps`. A slide (`slide.rs`) runs instead of the walk's slices while the ground under the middle is steeper than `MaxSlopeAngle` and not a wall: gravity along the slope up to the walk speed, steering only across it, snapped down to the slope after the walls, falling off its edge, and handing its speed to AP2b's momentum where the ground is walkable again. Both are state in `ClimbState` (`kick`, `slide`) and in `Moved`; protocol 37. The server holds up a character with `WallJump` beside any wall, as it must for a chain of wall jumps (`climb::holds_on`; the check used to ask only for a climb speed). Acceptance: the 100 earlier character tests and every net test pass unchanged; 8 new character tests; a wall jump and a jump onto a 50° slope and the slide down under `--emulate 75,10,2` with either authority, no flags, corrections or snaps. Cost (200 walkers among 400 pillars, release, six runs each): defaults 5.33 ms against 5.33 ms before (0%); with both on for every walker 5.94 ms (+11%, the slide's ray down each step; a wall jump's rays run only when Jump is pressed in the air).
- **Built, AP2e: movement presets and the Movement Playground** ([scripting/api-character.md](../../scripting/api-character.md), Movement presets). `MovementPreset` ("Classic") on both controllers; a new name writes 24 movement properties in `World::set_property` (`core/src/movement_preset.rs`), as a new `Material` writes `Metalness` and `Roughness`; the same name again or "Custom" writes nothing, so tuning after picking is kept. The presets are Classic (the defaults, so nothing changes for existing games), Realistic, Arcade, Platformer and Shooter (the plan's "First-Person Shooter"; a shorter value to type). A property that writes others has to go first wherever several properties are set at once, and its writes have to travel even when they end where they started; the Material special cases in the world file, prefabs, saved slots, replication and Collaborate (capture, apply, history) became `core::writes_others` and `core::may_write`, which fixed the same latent case for a Material change with a Metalness tuned back. Protocol 38 (a class default changed). A controller with `SlopeSlide` is now stepped while idle, so an NPC put on a steep slope slides. The Movement Playground (`crates/samples/projects/movement`) has a pad per preset and a runner per traversal move; `player/src/movement_tests.rs` checks it headless.
- Prediction: each state into `CharacterState`; server checks per mode.
- **Acceptance**: the 52 character tests and the MP6a prediction tests unchanged with defaults; corner test set (90°, 45°, thin pillars, 0.2-unit rails) never stuck with Capsule; coyote 100 ms and buffer 150 ms within one frame at 30, 60 and 144 fps; under `--emulate 75,10,2` no correction above 0.5 units in 60 s of scripted movement; S10k Characters step within 5%.

### 8.3 AP3 destruction

- Generate also writes `<name>.fracture.json`: each piece's neighbours with their shared face area (pieces sharing a bisector face), volume and centre.
- `Fracture` gains `DamageMode` ("Shatter" = today, "Progressive"), `Strength`, `ConnectionStrength`, `Supports` (pieces touching anchored parts at Generate, editable), `MaxActivePieces`.
- Progressive: impacts (relative speed × reduced mass at the contact, as today) damage pieces near the contact; a piece over its strength breaks its connections; the connected components of the graph that still touch a support stay, and each other component becomes one welded assembly (one rapier body). Pieces never become individual bodies while connected.
- Budgets: pieces released per step, active pieces per world, debris lifetime; far cosmetic debris (no `CanCollide` with characters) may be client-only.
- Replication: a piece release is one message (fracture id + piece list), not a create per piece; the pieces' motion goes through motion as assemblies.
- **Acceptance**: a localized hit releases only pieces within the damaged region; removing a support collapses unsupported sections; ≤ `MaxReleasesPerStep` per step; late-joining players get the same piece state; existing `destruction` sample and tests unchanged in Shatter mode; a 200-piece wall's release costs ≤ 2 ms on the desktop in its worst step.

### 8.4 AP4 force volumes

- One `ForceVolume` Part class: `ForceType` (Directional, Gravity, Wind, Radial, Vortex, Conveyor, Launch), `Strength`, `Direction` (attachment or vector), `Falloff` (None, Linear, InverseSquare) with `BlendDistance`, `Priority`, `Combine` (Add or Override), `AffectsCharacters`, `AffectsBodies`; its own `CollisionGroup` is the filter. Magnets are Radial with a negative strength.
- Bodies: membership from rapier's sensor intersection pairs (no world scan); forces in the fixed step beside buoyancy. Wind adds to `GlobalWind` for `WindAffected` parts. Conveyors set the contact's tangent velocity in the existing hook.
- Characters: a point query per controller per frame; Launch sets the fall velocity; Gravity scales the fall.
- **Acceptance**: only bodies in the volume and its groups are pushed (test); two overlapping volumes resolve by `Priority` then `Combine` identically on server and player; a 50-volume, 1,000-body scene adds ≤ 0.3 ms of physics on the desktop; no per-step cost without volumes.

### 8.5 AP5 vehicles

**Status (2026-12-15, vehicle system V1):** built so far: an automatic gearbox with a fixed torque curve (`Gears`, `IdleRpm`, `RedlineRpm`), foot brakes (`BrakeStrength`), Ackermann steering, steering that lessens at speed, body roll and anti-roll bars, and surface grip from the ground's friction, behind `VehiclePreset` (see `docs/architecture/physics.md`, Driving model). Still to do from this list: a torque curve of the game's own, manual shifting, differential split, TCS, ABS, centre-of-mass offset, detachable wheels and the other vehicle kinds. Drivetrain (`EngineTorqueCurve` as a NumberSequence, gears, automatic/manual, differential split, traction control, ABS) in `vehicles.rs`; surface grip from the ground's friction; `CenterOfMassOffset`; wheels detach through breakable welds; watercraft on AP1 (buoyant hull, `Thruster` as a VectorForce preset, rudder as a hinge with drag); specialized vehicles one at a time (hovercraft, then aircraft and helicopters as aero surfaces, motorcycles with balance assist, tracks last). **Acceptance**: the existing vehicle tests and sample unchanged; a car on Ice brakes ≥ 3× further than on Concrete; stable at 30–240 fps; 32 cars ≤ 1 ms of physics on the desktop.

### 8.6 AP6 ropes and cloth, AP7 ragdolls and soft bodies

- **AP6.1 (gate)**: an ignored benchmark and stability test set on rapier's soft bodies (the AP0 scenes plus attached ropes under load, cloth on a moving box, 1,000 frames of random impulses, a NaN fuzz). Proceed only if a 64-particle rope and a 32×32 cloth each cost ≤ 0.1 / 0.5 ms a step on the desktop, never produce a non-finite value, and attached ends stay within 0.05 units.
- **AP6.2/6.3**: `Rope` (between two Attachments, `Length`, `Segments`, `Stiffness`, `BendStiffness`, `Damping`, `WindAffected`, `Thickness`) and `Cloth` (a MeshPart's grid, `PinnedRegion` or pinned Attachments, `Resolution`, `Stiffness`, `BendStiffness`, `Damping`, `Thickness`, `WindAffected`, `Cosmetic`) owned by `Physics`; wind per particle from `GlobalWind` and volumes; positions written to `scene` as a dynamic mesh; replication: cosmetic ones simulate on each device, authoritative ones send endpoint and a few particle positions under the motion budget.
- **AP6.4** quality: `SimulationQuality` (iterations and resolution) per Instance plus a graphics-side limit that only cosmetic ones obey.

**Status (2026-12-23, ropes):** `Rope` built (AP6.2) as listed, plus `Mass`, `Color`, `Material`, `CanCollide` and `Enabled`; see `docs/architecture/physics.md`, Ropes. Gate results on the cloud container (release, `ap6_rope_step_cost`): a 64-point rope adds 0.07–0.13 ms a step (the AP0 desktop is about twice as fast), nothing non-finite in 1,000 frames of random pushes, attached ends within 0.05 units. Ropes are simulated on each device, not replicated yet. `LinkMesh` draws a rope with a model of the project's (chains, cables). `Cloth` (AP6.3) built hanging from a top edge between two Attachments (`Pinned` Edge or Corners instead of `PinnedRegion`, no `Cosmetic`: every cloth is simulated per device); a 16 × 16 cloth costs about 1 ms a step on the cloud container and 32 × 32 3.6 ms, so the 32 × 32 ≤ 0.5 ms desktop gate isn't met (auto resolution stops at 16 across). AP6.4 not built.
- **AP7.1** active ragdolls: motors on ball sockets (rapier's angular motors), `PhysicalAnimation` targets from the Animator's pose each step, blend weights per body part, balance assist as an AlignOrientation on the pelvis, partial activation, recovery into `GetUp`.
- **AP7.2** soft bodies: `SoftBody` on a MeshPart (`volumetric_skinned` from its mesh at a cell size, `Stiffness`, `VolumePreservation`, `ShapeMatching`), drawn by skinning the mesh to particles.

### 8.7 AP8 and AP9

Reports with prototypes, after AP6/AP7, as the brief says.

### 8.8 Proposed budgets (60 Hz, 16.67 ms a tick, on the reference desktop)

| Subsystem | Typical game | Heavy scene | How it's measured |
|---|---|---|---|
| Physics step, all of it | ≤ 3 ms | ≤ 6 ms | `Physics` stage, `--bench` |
| Buoyancy | ≤ 0.3 ms / 200 floating | ≤ 1.5 ms / 1,000 | new stress level |
| Force volumes | ≤ 0.1 ms / 10 volumes | ≤ 0.3 ms / 50 volumes, 1,000 bodies | new stress level |
| Characters | ≤ 0.1 ms each | ≤ 1 ms / 32 | `Characters` stage |
| Destruction | ≤ 0.5 ms a release | ≤ 2 ms worst step | `ap0_`-style scene |
| Ropes and cloth | ≤ 0.5 ms | ≤ 2 ms | AP6.1 scenes |
| Server tick, 32 players | ≤ 8 ms median | ≤ 12 ms p99 | `--bench-clients 32` |
| Server network send, 8 players | no more than today's +10% | no more than today's +10% on bodies mainstream | `Network send` stage, `--bench-clients 8` |
| Bandwidth | ≤ 24 kB/s per player of motion (today's budget) | same, with priority | `--bench-clients` |

These are set from this baseline, desktop and cloud (section 5); each phase's PR measures against the desktop column.

## 9. Compatibility and other risks

| Risk | Where | Mitigation |
|---|---|---|
| Plastic's density is 1.0, the same as fresh water: most parts in existing projects would neither float nor sink | `PhysicalProperties::CLASSIC` | Decision D1 |
| Existing projects with terrain water or water Parts suddenly float things | LE4 terrain water, water materials | `BuoyancyEnabled` per body of water; decision D2 |
| Every new class default raises `PROTOCOL_VERSION`; older clients refuse | `net/CLAUDE.md` | One bump per phase; Hello stays readable |
| Characters as kinematic bodies (AP2a) change contacts in old worlds | ADR-0007 | Format-gated or tested against `BEFORE_PHASE_34`-style recorded positions |
| Destruction releases flood the motion budget | `MOTION_BUDGET` 24 kB/s | Release messages, assemblies, priority, budgets |
| rapier soft bodies are newer code | vendored rapier | AP6.1 gate; upgrades carry `vendor/README.md`'s patch |
| CPU wave port drifts from the shader | `water.wgsl` | A GPU test holding them equal |
| More per-step passes cost every scene | `Physics::step` | Each pass skips with nothing to do (no water, no volumes); measured |
| AP naming clashes with animation production's AP1–AP7 | docs | Section header note; this folder |

## 10. Decisions for Paul

- **D1 Water density against Plastic.** (a) Water `FluidDensity` defaults to 1.0 (real water); Plastic parts hover, Wood floats, Metal sinks. (b) Default 1.2, so Plastic floats gently. (c) Change Plastic's density to 0.7 for new projects only. Recommended: (a), with the Plastic behaviour documented and a "Floaty" preset, because it keeps real units and old projects unchanged.
- **D2 Existing water.** Does buoyancy turn on in projects that already have water (terrain flood, painted, water-material Parts)? Recommended: on for terrain water, and a water-material Part becomes a body of water only when it is a `WaterVolume`, so nothing changes for a decorative Part.
- **D3 Physical waves default.** Recommended: off (`WavePhysics` false): floating on the rest level is cheaper and steadier, and waves are opt-in per body of water.
- **D4 Where the program's results go.** Recommended: this folder, one file per phase, the wiki's Physics page updated per PR.
- **D5 Start AP1** as section 8.1, in the PR order given.

## 11. Sample projects

| Brief | Plan |
|---|---|
| Physics Playground | Extend `samples/projects/physics` |
| Aquatic Playground | New (AP1) |
| Movement Playground | New (AP2), extends `character` |
| Destruction Lab | Extend `destruction` (AP3) |
| Environmental Physics Lab | New (AP4) |
| Vehicle Proving Ground | Extend `vehicle` (AP5) |
| Cloth and Rope Lab | New (AP6) |
| Physical Animation and Soft Body Lab | New (AP7) |
| Multiplayer Physics Playground | New, run with `--bench-clients` and bots (after AP1) |
| Physics Stress Test | The stress `bodies` workload, plus floating, volume and destruction levels |
