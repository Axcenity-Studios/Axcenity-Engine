# Performance initiative: audit and implementation matrix

Audited 2026-11-28 at main `6801413` (after PR #461), from the source, the wiki ([System inventory](../../../wiki/Architecture/System-Inventory.md), [Known bottlenecks](../../../wiki/Performance/Known-Bottlenecks.md), [Profiling](../../../wiki/Performance/Profiling.md), [Optimization log](../../../wiki/Performance/Optimization-Log.md)), `docs/benchmarks.md`, `docs/rendering/performance.md` and the Desert Homestead results. Where a row says *measured*, the number is from those records; nothing here was re-timed for the audit.

**Status codes** (the brief's section 3): **1** implemented and working, **2** implemented, needs optimization, **3** partial, **4** implemented, needs architectural work, **5** missing, **6** incompatible with the architecture or supported hardware today, **7** unnecessary (an equivalent or better implementation exists).

**Priority**: **P0** next, **P1** this initiative, **P2** after P1 or when a measurement calls for it, **—** not planned (reason given).

## What the engine is, in one paragraph

A Rust workspace of 46 crates (`core` Instance tree in a generational arena, no ECS by ADR-0002; `sim` frame schedule shared by the editor, player, server and test runner; `render` on wgpu 30 with DX12 on Windows and Vulkan elsewhere; `scene` turns the World into a `DrawList`; rapier physics on its own threads; Luau scripting; renet networking; egui editor). A frame runs on one thread ([Threading model](../../../wiki/Architecture/Threading-Model.md)) with work fanned out to rayon (frame planning, encoding in parts, terrain, snow caps, cooking), physics' own pool, the asset loading workers, the navmesh worker and the background upload thread. The renderer orders passes by hand. Desert Homestead at Ultra is GPU-bound on the owner's desktop and within 1.3× of Unity HDRP and level with Unreal 5.9 ([baselines.md](baselines.md)); the frame thread (3.8 to 4.5 ms there) is the next limit.

## Phase 1: profiling and benchmarking

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Main-thread frame time, per-step times | 1 | `core::bench` (`Laps`, `StageSamples`), `sim/src/steps.rs` | Same step names on every host | — | — | — | — | existing | — |
| Render-thread time | 1 | `render/src/renderer/cpu_timer.rs` (`CpuSection`, fifteen sections) | — | — | — | — | — | existing | — |
| Worker-thread utilization, lock contention, task overhead | 3 | Tracy spans (`--features profile-tracy`); physics `ThreadTimes`, anim `PosingThreads` | No per-pool busy share in the Profiler; no contention counters | Add per-pool busy time where pools already time themselves (physics, posing, encoders) to the report of PI-2; Tracy stays the tool for locks | Shows when a pool is the limit | S | PI-2 | unit | P2 |
| Physics, animation, scripting, networking, asset loading time | 1 | Profiler Game tab, `--bench` steps, script profiler (Record) | — | — | — | — | — | existing | — |
| Memory allocation tracking | 3 | Profiler Memory tab (G7): by kind and class, budgets | No allocation *rate* (allocations per frame) | A counting allocator behind a feature flag for `--bench` only (a `GlobalAlloc` wrapper needs `unsafe`, which the workspace denies outside the debugger: ask before adding) | Finds per-frame churn | S | Paul's OK on `unsafe` | bench | P2 |
| GPU timestamps per pass | 1 | `renderer/gpu_timer.rs`: 15 `FramePass`es, per cascade, prepass and scene by drawn part, four readback buffers (no stall) | Needs `TIMESTAMP_QUERY`; the player times only while asked | — | — | — | — | existing | — |
| GPU timing for terrain, vegetation, particles, transparency, upscaling, transfers | 3 | `DrawnPart` splits the prepass and scene by part; particles and post are passes | Uploads (transfers) aren't timed; upscaling is inside Post | Add an Uploads stamp and split Post's upscale if PI-4 needs it | Attributes PI-4's cost | S | PI-4 | GPU test | P2 |
| Average, median, 1% and 0.1% lows, spread, percentiles | 1 | `core::bench::BenchRun` (`--bench`: average, 1% low, 0.1% low, std dev, p99) | Editor Profiler shows 120-frame averages only | PI-2 brings the same numbers to the editor | One set of numbers everywhere | S | — | unit | P0 |
| Draw calls, batches, triangles, culled items and casters, LOD spread, GPU memory by kind | 1 | `RenderStats`, Profiler Graphics tab, `--bench` "each frame" | Indirect draws: none exist | — | — | — | — | existing | — |
| Shader compilation and pipeline creation time | 1 | `log` lines at startup; surface shaders cached by hash in memory; `--bench-report` notes the startup pipeline time and the disk cache's state (PI-3) | Lavapipe: 28 to 31 s at startup, all in the driver, which no cache shortens there | Desktop Vulkan timing (R4) | Startup and first-sight stutter | M | — | bench cold/warm | P1 |
| Editor Profiler (CPU and GPU graphs, per-pass, memory, scripts) | 1 | `editor/src/profiler.rs`, `profiler/scripts.rs`, Reports tab `profiler/reports.rs` and `capture.rs` (PI-2), shared format `perf-report` (PI-2b) | Was live only; now recordings are saved as JSON, CSV and Markdown with the machine, GPU, build and settings, compared with thresholds, and `--bench-report` writes the same from the CLI | PI-2: Capture (a span of Play), export JSON and Markdown, compare with a saved report, filter rows | Shareable, comparable evidence | M | — | unit + GUI harness | P0 |
| CPU- or GPU-bound indicator | 1 | `--bench` "bound", Profiler | Only reliable where the GPU is the limit (clocks follow load; documented) | — | — | — | — | existing | — |
| Profiling off in production | 1 | Tracy compiled out unless the feature is on; timers only while asked | — | — | — | — | — | existing | — |
| Automated regression benchmarks with baselines | 1 | `axcenity-bench-check` against `benchmarks/baselines.json` (scenes s10k, crowd, streaming, showcase views), per-machine baselines | GitHub Actions runs only for release tags by Paul's rule, so it runs by hand | Keep it by hand; PI-8 adds stress scenes to it | — | — | — | existing | — |

## Phase 2: visibility and culling

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Object frustum culling (spheres), per view | 1 | `render/src/renderer/culling.rs`, `plan_draws`, `casters_in_views` | Measured: edge view GPU 2.3 → 0.8 ms (graphics Phase 12) | — | — | — | — | existing | — |
| Hierarchical spatial culling | 2 | Clusters (`DrawList::chunks`, `renderer/clusters.rs`) keep groups' bounds; streaming partition units | Overgrown Street's frame thread: culling 4.3 ms, LOD 2.2 ms (realism thread's profile, 2026-11-28) | Cull and pick levels per cluster before per item where a cluster is wholly in or out | Frame thread in dense scenes | M | — | `tests/grouped_items.rs` (pictures identical), CPU sections | P1 (after PI-6) |
| Parallel CPU culling | 1 | Frame planning shared over rayon (`docs/rendering/performance.md`, "Sharing the frame's planning") | — | — | — | — | — | existing | — |
| GPU culling, Hi-Z occlusion | 7 / — | Built on `perf/occlusion-culling`, measured about nothing, **dropped by Paul 2026-11-28**; `occlusion_probe.rs` measures what it would hide (5 to 10% of items in Overgrown Street) | Graphics Phase 15's measurement: hidden items' pixels already fail depth; their cost is vertices | Revisit only when a measured scene's prepass and scene time is mostly hidden items | — | — | — | — | — |
| Distance and screen-size culling, LOD fades | 1 | `DrawItem::cull_distance`, `lod.rs` (hysteresis, cross-fades) | — | — | — | — | — | existing | — |
| Shadow caster culling | 1 | Per cascade box (`casters_in_views`), painted-plant shadow reach (`ShadowReach`) | — | — | — | — | — | existing | — |
| Light influence culling | 1 | Tiled lights (`lighting.rs`), lamp shadow layers kept by fingerprint (`lamp_shadows.rs`) | — | — | — | — | — | existing | — |
| Particle emitter culling | 3 | GPU particles move every emitter | Off-screen emitters still simulate on the GPU | Measure an off-screen emitter's cost first (0.10 to 0.13 ms fixed per sort today) | Small | S | PI-8 particles scene | bench | P2 |
| Terrain patch culling, vegetation culling | 1 | Chunks culled per view; foliage cull distance and levels | Terrain chunks are each their own draw (see Phase 3) | PI-6 | — | — | — | — | — |
| Occlusion debugging | 1 | Editor Culling overlay, LOD Inspector, debug views | — | — | — | — | — | existing | — |

## Phase 3: GPU-driven rendering

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Indirect and multi-draw indirect drawing, GPU compaction, GPU LOD | 5 (by measurement) | — | Encoding 3,650 draws costs about 1.15 ms of the frame thread in Desert Homestead; GPU culling saved about nothing | Not now. The cheaper lever is fewer draws: PI-6 (terrain) and the realism thread's "plants kept on the GPU" note. Reconsider if encoding stays the frame thread's limit after PI-6 | — | L | PI-6 result | — | — |
| Material grouping, pipeline-first order | 1 | `pipeline_rank` in `lighting.rs` (2026-11-26, 0.25 to 0.5 ms saved) | — | — | — | — | — | existing | — |
| Bindless textures, descriptor indexing | 6 / — | The item shader binds 16 textures, wgpu's default limit (render `CLAUDE.md`) | Would rewrite every material binding and every shader's inputs; no measurement shows binding changes as the limit after pipeline-first order | Not planned | — | L | — | — | — |
| Batched submission, encoding in parts | 1 | `renderer/encoders.rs` (4.00 → 1.57 ms, 2026-11-25) | — | — | — | — | — | existing | — |
| Terrain chunks as one buffer | 5 | Each chunk its own mesh and draw, in the prepass, scene and every shadow view (about 1,400 of 4,345 draw calls in Desert Homestead) | Measured | **PI-6**: one vertex and index buffer per terrain, chunks as ranges; one draw per visible run | 0.2 to 0.3 ms of recording (estimate) | M | — | pictures identical, CPU sections | P1 |

## Phase 4: geometry, instancing, levels of detail

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Automatic instancing of repeated meshes | 1 | Batches by mesh and material (`plan_draws`); MeshParts share meshes (I8); GPU skinning shares primitives | — | — | — | — | — | existing | — |
| Per-instance material variation | 1 | Instance colour, emissive and fade in `InstanceRaw` | 16 vertex attributes used (no room without packing) | — | — | — | — | — | — |
| Automatic mesh simplification and LOD generation at import, cached | 1 | `meshopt` (vendored), "cached simpler copies" (L2), tree LODs (#449 to #460) | — | — | — | — | — | existing | — |
| Screen-space error LOD, hysteresis, smooth transitions | 1 | `lod.rs` | — | — | — | — | — | existing | — |
| Skeletal LODs | 3 | GPU skinning; character LODs not generated | Characters measured cheap (0.05 ms for 20); no stress scene of 1,000 | Measure with PI-8's 1,000-character scene first | — | M | PI-8 | bench | P2 |
| Manual LOD overrides | 1 | A model's `_LOD1..` objects, `_PROXY` stand-ins | — | — | — | — | — | existing | — |
| Hierarchical LOD (clusters, proxies for groups) | 3 | Tree stand-ins in the far cascade and ray traced scene (`STAND_IN_LEVEL`, #460); ray groups merge small still items per ground square | No merged proxy for a group of buildings | Measure on a city stress scene (PI-8) before building | — | L | PI-8 | bench | P2 |
| Meshlets, mesh shaders, virtualized geometry | — | — | Not justified by any measurement; wgpu's mesh shader support is experimental and not on every backend | Not planned | — | — | — | — | — |

## Phase 5: shadows

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Cascades, stabilization, caster culling, filtering | 1 | `docs/rendering/shadows.md`, `schedule_cascades` | — | — | — | — | — | existing | — |
| Distant cascades updated less often | 1 | Farthest cascade one frame in four (`FARTHEST_CASCADE_TURN`, #438), far-cascade LOD and stand-ins (#460) | — | — | — | — | — | existing | — |
| Lamp shadow caching with invalidation | 1 | `lamp_shadows.rs`: kept by a fingerprint of everything the shaders read, moving casters drawn over | — | — | — | — | — | existing | — |
| Sun cascade caching of still casters | 5 | — | Sun cascades are drawn whole each time they update | Investigate after PI-10: still casters into a kept map per cascade only while the sun and cascade box are still; needs the same fingerprint discipline as lamps | Shadows are 0.8 to 1.4 ms in Desert Homestead (estimate of saving unknown) | L | PI-10 | pictures identical while still and moving | P2 |
| Slim shadow instance stream | 5 | Shadow views copy 176-byte instances, read 88 | Measured byte counts | **PI-10** | CPU copy and upload per caster | M | — | pictures identical, CPU sections | P1 |
| Contact shadows | 1 | Realism thread's RP1 | — | Theirs | — | — | — | — | — |
| Virtual shadow maps | — | — | No measurement shows cascades as the scaling limit | Not planned | — | — | — | — | — |

## Phase 6: lighting and adaptive rendering

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Tiled (Forward+) lights, per-tile light lists | 1 | `lighting.rs` | No stress scene of 1,000 lamps | PI-8's lights scene measures it | — | — | PI-8 | bench | P2 |
| Probe GI, its incremental and adaptive updates, the 1.5 ms rule | — | Realism thread (RP2) | — | Theirs | — | — | — | — | — |
| Half-resolution AO, traced shadows at half (#447), AO rays (#452) | 1 | Merged 2026-11-28 | — | — | — | — | — | existing | — |
| Clouds traced at half size, then per pixel | 1 | `cloud_trace.rs` (0.04 to 0.44 ms) | — | — | — | — | — | existing | — |
| Volumetric fog at froxel resolution | 1 | `volumetric_fog.wgsl` (0.38 ms against Unity's 0.88) | — | — | — | — | — | existing | — |
| Transient targets, resources alive only while used | 1 | `FrameTargets` (ADR-0009) | No aliasing between passes (no render graph, ADR-0009) | Not planned while ADR-0009 stands | — | — | — | — | — |

## Phase 7: resolution, anti-aliasing, upscaling

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Configurable internal resolution | 1 | `GraphicsSettings::render_scale` | — | — | — | — | — | existing | — |
| Spatial upscaling | 1 | `upscale.wgsl` (FSR 1 EASU and RCAS, MIT, in `NOTICE`) | — | — | — | — | — | existing | — |
| Temporal upscaling | 1 | TAA history read through Catmull-Rom (`temporal.wgsl`), `ultra-rt-all-upscaled.json` | TAA quality decisions are RP7's | — | — | — | — | — | — |
| Dynamic resolution (target frame time, limits, smooth changes, GPU-bound detection) | 5 | `render-types` `ResolutionSteer` (PI-4), the player | Not in the editor's viewport yet; desktop timing pending | **PI-4**: an opt-in controller in `render-types` (pure, unit-tested) fed by the GPU frame time; changes in steps with hysteresis; UI stays native; `--bench` reports the scale it ran at | Holds a target on weaker GPUs without a preset change | M | — | unit + lavapipe run + desktop | Done (player) |
| FSR 2/3, DLSS, XeSS | — | — | FSR 2/3 (MIT) would replace the in-house temporal path the realism thread is judging in RP7; DLSS and XeSS ship vendor SDKs under their own licences | After RP7, as an optional plugin boundary if wanted: Paul's call (licensing, section 27) | — | L | RP7 | — | — |
| MSAA, FXAA, TAA | 1 | MSAA stays Ultra's default until RP7 | — | — | — | — | — | — | — |

## Phase 8: advanced GPU

| Feature | Status | Reason |
|---|---|---|
| Async compute, variable rate shading, mesh shaders | 6 | Not exposed by wgpu 30 on every supported backend (one queue; no VRS); mesh shaders are experimental where present |
| GPU particles, GPU skinning and posing | 1 | `gpu_particles.rs`, `posing.rs` |
| Pipeline and shader caches | 5 | PI-3 |
| Pipeline-first draw order, reduced binding changes | 1 | 2026-11-26 |

## Phase 9: CPU and threading

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Job system (pools, parallel loops, background jobs) | 3 | rayon's global pool (render planning, encoders, terrain, snow caps, cooking), physics' pool (`physics/src/threads.rs`), loading workers (`assets/src/loading.rs`), navmesh worker, upload thread | No central scheduler or priorities; worker counts from `available_parallelism` per pool. No measured contention or oversubscription | Not replaced (the brief's own rule). Document the pools and their counts in the Threading model page; measure oversubscription on a 4-core machine in PI-8 | — | S | PI-8 | bench | P2 |
| ECS | 7 | No ECS by ADR-0002; class and tag index (M2) answers "find all X" | — | — | — | — | — | — | — |
| Transform dirty flags, cached world transforms | 1 | Retained draw items (M4), `motion_revision`, physics sync reads moved parts only (M3) | Copying retained items about 1.2 ms per 10,000 parts | Spatial item chunks for still parts: done in the player (PI-16) | 1 ms per 10,000 parts (measured cost) | M | — | `bench_mesh_parts` | P2 |
| Multithreaded physics | 1 | rapier `parallel` on physics' own threads (L4) | Physics is still the largest simulation cost | — | — | — | — | — | — |
| Parallel animation | 1 | Posing threads (`anim` `ThreadTimes`) | — | — | — | — | — | — | — |
| Scripting | 2 | M6 scheduler, chunk cache, coroutine reuse | Property reads about 4,000 instructions each (mlua) | Upstream mlua work (L3); not in this initiative | — | — | — | — | — |
| AI scheduling | 2 | Navmesh on a worker (M13) | Navmesh look re-reads turning anchored parts on the game thread (2.9 to 3.9 ms worst) | Move the read off the frame | spikes | M | — | bench | P2 |
| Audio | 1 | kira on its own thread | — | — | — | — | — | — | — |
| Event dispatch | 2 | `fire_changes` skips Instances with no handler (#84) | — | — | — | — | — | — | — |

## Phase 10: memory and resources

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Pool, arena, frame allocators | 7 / — | Instances in a generational arena; caches own their data; per-frame vectors kept and cleared in the hot paths | No measurement shows allocator cost | Measure allocation rate first (Phase 1 row) | — | — | — | — | — |
| GPU memory budgets, eviction, deferred release | 1 | `texture_budget.rs`, `undrawn.rs` (ADR-0051), a quarter of the card's memory | NVIDIA and Intel cards on Linux don't report memory; Windows read not run | A reader through the Vulkan memory budget extension needs `unsafe` in wgpu-hal: blocked by the workspace's `unsafe` rule; NVML is a new dependency. Paul's call | Right budgets on those cards | M | Paul | — | P2 |
| Resource deduplication | 1 | Shared meshes (I8), asset cache by ID | — | — | — | — | — | — | — |
| Memory reporting, leak detection | 1 | Profiler Memory tab, server `--stats` Instance and Lua counts under churn (MP2) | Server stats have no process memory | PI-1 | — | — | — | — | — |
| Graceful memory pressure | 3 | Texture budget drops mips; meshes leave past budget | No system memory pressure response | Measure with PI-8's asset streaming scene | — | M | PI-8 | — | P2 |

## Phase 11: assets, streaming, shaders

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Background loading and decoding, tickets, priorities | 1 | `assets/src/loading.rs` (M5), `LoadTicket`, `ContentProvider:PreloadAsync` | Physics still blocks for collision shapes | — | — | — | — | — | P2 |
| Background uploads | 3 | `uploads.rs` while streaming | Outside a streaming world first sights upload on the frame thread (30 to 62 ms stalls at five Desert Homestead tour cuts) | Rejected once for white textures; a preload behind the loading screen as the editor does is the safer path | Tour cut stalls | M | — | bench (tour cuts) | P1 |
| Texture compression, cooked assets | 1 | BC7, BC5 (L2), cooked packs (G12) | — | — | — | — | — | — | — |
| Mip streaming by screen size | 3 | Budget drops least recently drawn mips | Not driven by on-screen size | After PI-8's asset scene shows a need | — | L | PI-8 | — | P2 |
| Virtual texturing | — | — | Not justified by any project's size yet | — | — | — | — | — | — |
| Persistent shader and pipeline caches | 1 | Disk pipeline cache on Vulkan (PI-3, `render/src/pipeline_cache.rs`); DirectX 12 and Metal keep the driver's | No gain on lavapipe (it stores nothing in an app cache); native Vulkan unmeasured | R4 on the desktop | Startup | M | — | cold and warm | P1 |
| Pipeline prewarming | 3 | Built-in pipelines at start; surface shaders on first use | First use of a surface shader can hitch | Compile a project's surface shaders behind the loading screen, after PI-3 | First-sight stutter | S | PI-3 | — | P2 |

## Phase 12: large worlds

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Spatial partition, distance streaming, persistent entities, async cell loads, unloading, editor view | 3 | `core::streaming` (Phase 80, off by default), R16 overlay, data layers | A flat Model is one unit; a Folder moving or more than 256 moves at once still split everything again (35 ms at 51,000 parts); tree changes otherwise follow the moves log (PI-7) | **PI-7** done | Spikes | M | — | `streaming/patch/tests.rs`, `streaming_tests.rs`, bench | Done |
| Floating origin | 5 | Positions are f32 studs (`core::value::Vector3`) | At 16,000 studs (about 5.6 km) an f32 step is 0.002 studs, under a millimetre, but vertex positions transformed in world space lose more; the brief's 64 km² world is ±11,400 studs | Measure vertex jitter at 10,000 studs first; camera-relative rendering is the likely first step, not a floating origin | — | L | measurement | — | P2 |
| Terrain streaming and chunk LOD | 3 | Chunk meshes, weights on a worker while streaming | — | — | — | — | — | — | — |
| Physics activation regions | 1 | `Physics::set_far_sleep` (Phase 80) | — | — | — | — | — | — | — |
| Predictive streaming | 5 | — | — | After PI-7 | — | M | PI-7 | — | P2 |

## Phase 13: vegetation and particles

Covered by the foliage work (#449 to #460: Mtree-style trees, GPU grass, LODs, stand-ins, shadow reach), clusters, the Desert Homestead rounds and GPU particles; see the Phase 2 to 5 rows. Open: two dust emitters cost 0.34 to 0.42 ms at 1080p by fill (Known bottlenecks), to be measured by layers per pixel.

## Phase 14: dedicated server and networking

| Feature | Status | Where | Limits and bottlenecks | Proposal | Benefit | Complexity | Depends on | Testing | Priority |
|---|---|---|---|---|---|---|---|---|---|
| Headless build with no graphics or audio | 1 | `axcenity-server`, enforced by `cargo tree` checks (server `CLAUDE.md`) | — | — | — | — | — | existing | — |
| Configurable simulation rate | 5 | `FRAME` is a fixed 1/60 s in `server/src/main.rs` | — | **PI-1** `--tick-rate` | CPU per server | S | — | headless test, bench | P0 |
| Idle server cost | 5 | A server with nobody connected runs every step 60 times a second | — | **PI-1** `--idle-tick-rate` (opt-in) | Density for hosted idle servers | S | — | idle CPU measured | P0 |
| Server profiling | 3 | `--stats` (frame p50/p95, players, RTT, loss, bandwidth, Instances, Lua memory), `--bench` steps | No process CPU or memory, no per-player cost, no spike count | **PI-1** | Hosting diagnostics | S | — | unit | P0 |
| Graceful shutdown, long-running stability | 1 | MP2 churn and flood operations tests | 24-hour run not done | PI-8 long run, by hand | — | — | — | — | P2 |
| Interest management, relevance | 1 | Streaming per player (`net/src/streaming.rs`), 4,000 Instances a second nearest first | — | — | — | — | — | — | — |
| Delta updates, quantized motion, priority, bandwidth budget | 1 | `replicate.rs` sends only changes; `motion.rs` quantized, prioritized by distance, budgeted | — | — | — | — | — | existing | — |
| Snapshot compression | 3 | postcard (S10k 1.02 MB) | No general compression | Measure join time over a real link before adding a compressor (new dependency) | Join time | S | measurement | — | P2 |
| Prediction, reconciliation, interpolation | 1 | MP6a, smoothing 0.1 s behind | Predicted physics bodies (MP6b) is Paul's call | — | — | — | — | — | — |
| Teleport replication spike | 2 | At most 1,000 Instances a frame (`CREATES_PER_FRAME`, PI-7): a teleport costs 6.5 to 8.4 ms over two or three frames, was 10 to 17 ms in one | A player's tick still goes over all their units' members (about 5 ms every 0.2 s) | PI-12, PI-13 | Server spikes | M | — | bench | Done |
| 128 to 256 simulated clients | 3 | `axcenity-bots --count n` (MP1) | `MaxPlayers` 8 by default (`--max-players`) | PI-8 runs bots at 32, 128, 256 | Density evidence | S | PI-1 | bench | P1 |

## Phase 15: editor

| Feature | Status | Where | Notes | Priority |
|---|---|---|---|---|
| Viewport and Play | 1 | Editor and player draw the same at the same camera (2026-11-25, 2026-11-27) | Panels cost about 3.5 ms in the debug editor | P2 |
| Explorer and Console visible rows only | 1 | V7, V8 (#73) | — | — |
| Background import and cooking | 1 | `editor/src/cooking.rs` on rayon | — | — |
| Thumbnails | 1 | `editor-tools/src/asset_entry.rs` | Not measured for large libraries | P2 (PI-8 editor scene) |
| Repainting everything each Play frame | 2 | Known bottleneck (A9) | — | P2 |
| Progress and cancellation for long tasks | 3 | Cooking and imports report progress | Not audited per task | P2 |

## Phase 16: Performance Advisor

Status **1** since PI-5 (was 5): View > Panels > Performance Advisor (`editor-advisor`, [../../editor/performance-advisor.md](../../editor/performance-advisor.md)). Eleven rules over the viewport's last `RenderStats`, the Profiler's script recording, the last Play test and the world, measured findings kept apart from rules of thumb, each with evidence, severity and its documentation; two fixes (anchor still parts, lamp shadows off on short-reach lamps), previewed, confirmed, batched as one undo step. Not yet: `OverdrawStats` (it reads the picture back, only on request), per-pass GPU times (they need the desktop's numbers to set fair thresholds), ignoring a finding per project.

## Phase 17: hardware detection and presets

| Feature | Status | Where | Proposal | Priority |
|---|---|---|---|---|
| GPU capabilities, video memory | 1 | `Capabilities`, `video_memory.rs`; the full report (every optional wgpu feature by family, main limits, driver, texture budget, upscalers) is `render::gpu_report` in every performance report (PI-2b) | — | — |
| Presets Low to Ultra, Custom by overrides | 1 | `GraphicsSettings` presets and overrides, `automatic` | — | — |
| Measured recommendation | 1 | Graphics Benchmark (`editor-benchmark`): tiers from GPU p95, Apply with undo, keeps the project's settings unless applied | — | — |
| CPU cores and topology, system memory | 1 | `perf-report`'s `Machine` (PI-2b): CPU name, physical cores (Linux, Windows and macOS since PI-9), threads, memory, OS version, in every report and the Graphics Benchmark's report and window (PI-9). The benchmark budgets a built-in card with no memory of its own from the computer's and names the processor when the CPU sets the pace. CPU-heavy settings aren't lowered by core count: the benchmark measures each preset's CPU time already, and a preset fits only when CPU and GPU both do. Performance and efficiency cores, caches and the player's Automatic preset by device kind are not done: no hybrid CPU or built-in card to measure them on | — |
| Upscaler detection | 1 | FSR 1 needs nothing; no vendor upscalers | — | — |

## Phase 18: stress tests

| Workload (brief) | Status | Where | Priority |
|---|---|---|---|
| 100,000 entities | 2 | `stress:parts:high` (100,000 anchored parts), S10k, streaming world (51,000) | Measured (PI-8) |
| 100,000 repeated meshes | 2 | `stress:parts:high` (blocks of three kinds), `bench_scaling_parts` to 200,000 | Measured (PI-8, PI-13) |
| 100 million source triangles | 5 | — | PI-8 |
| 50,000 trees | 3 | Overgrown Street, Desert Homestead's 65,000 LOD groups | PI-8 |
| 1,000 dynamic lights | 1 | `stress:lights:high` (1,000 PointLights) | Measured: desktop GPU frame 1.49 ms at 2560 × 1440 (R6) |
| 10,000 rigid bodies | 1 | `stress:bodies:high` (10,000 awake blocks) | Measured (PI-8) |
| 1,000 skeletal characters | 1 | `stress:characters:high` (1,000 animated Noodles), crowd scene | Measured: desktop 234 fps, CPU-bound (frame thread 4.2 ms, GPU 2.1; R6) |
| 1 million GPU particles | 1 | `stress:particles:high` (1,000,000 out at once) | Measured: desktop GPU frame 6.3 ms, 4.4 of it the particles (R6) |
| 64 km² world | 3 | Streaming world (4 km) | PI-8 |
| 128 to 256 clients | 2 | The server's `--bench-clients` at 128 and 256 (PI-8): all stay in; Network send median 19.7 and 47.8 ms, about 0.17 ms a player | Measured (PI-8). Per-player work cut in PI-12's rest: each player's motion looks only at revised and unsettled parts, so 128 players' Network send median 18.1 → 7.9 ms (container) |
| 30 GB of assets, large editor scenes, 24-hour run | 5 | — | P2: needs the owner's assets and machine |

## PI-13: where existing systems stop scaling

Measured in the container on 2026-11-29 (numbers in [baselines.md](baselines.md#pi-13-scalability-limits)). Each system's load was stepped up until it stopped scaling or the step was big enough to say it doesn't stop within reach. Container times are about 2.5× the owner's desktop for CPU work. GPU-side limits (cascades, the texture budget's shrinking, anti-aliasing and upscaling cost) can't be measured on lavapipe and stay with the benchmark requests. "Cause" is from timers where a section is named, and from reading the code where it says so.

| System | Load stepped | Scales? | Limit and cause | Next |
|---|---|---|---|---|
| Streaming partition | 10k to 400k parts, 200 to 8,000 units | Yes | A split from scratch is linear (about 0.57 µs a part, 227 ms at 400k), and happens only for a new world or when patching gives up. After PI-7 a tree edit costs about 0.02 ms at any size. The refresh with nothing moved grows with units (0.4 ms at 8,000 units: it looks at every unit's bounds) and would reach 1 ms near a million parts | Nothing now |
| Retained draw list (`scene::DrawCache`) | 10k to 200k still parts | Linear, but in all parts, not in what changed | About 0.5 µs a part every frame with nothing changing (25 ms at 50k, 101 ms at 200k in the container). From the code, not split by timer: the cache visits every kept entry each frame (`World::get`, the revision check, and streaming's hidden check when streaming is on) and copies its items into a new `DrawList` | **Measured limit.** Keep still parts' items in shared groups between frames, as plants already are (`DrawList::chunks`), so a still frame copies none of them. **Done for the draw list (PI-16)**: 47.3 → 1.3 ms at 100k; the renderer's culling and instances by the group are left |
| Renderer frame thread (culling, batches, uploads, materials) | 8k to 161k items drawn | Linear in items | 7 → 87 ms from 10k to 200k parts. The largest section is Culling and batches (about 0.19 µs an item, 38 ms at 200k), then Uploads (instance data written each frame, 16.6 ms) and Materials (10.7 ms). Each item is looked at one by one every frame | **Measured limit.** The same change as the row above, carried into the renderer: cull, batch and keep instances per group of still items (the "Hierarchical spatial culling" row's proposal). P1, after PI-6 |
| Instancing | 10k to 200k parts of the same few kinds | Yes | 36 → 51 batches and 84 → 110 draw calls for 20× the parts | Nothing now |
| Shadow caster culling | 30k to 400k casters | Yes | Casters drawn stay at about 11,000 as the world grows; the rest are culled | Nothing now |
| Interest management (per player) | 1 to 64 players on the streaming world | No, in its worst frames | One shared 0.2 s tick (`net::streaming::Streams::frame`): every player's reconcile and rebuild run on the same frame, about 0.75 ms a player, so 26 to 29 ms every 0.2 s at 32 players and 46 to 77 ms at 64. A `RequestStreamAroundAsync` from anyone makes everyone tick early | Fixed in PI-12: each player's own turn, and a tick that looks only at units coming and going (worst frame at 64 players 284 → 65 ms) |
| Streaming a teleport to many players | Every player teleported at once (the tour does), 8 to 64 | No | `CREATES_PER_FRAME` (1,000) is per player, so a wave of teleports sends everyone's at once: 34 ms at 8 players, 63 at 16, 159 at 32, 280 at 64 | Fixed in PI-12: `CREATES_PER_FRAME_ALL` (4,000) shared, the player cut short first next frame. Left: the frame every player's region request lands in (about 58 ms at 64) |
| Delta replication (the replicator's compare and messages) | 1 to 64 players | Yes, for the median | Network send's median grows 2.73 → 6.21 ms (about 0.055 ms a player); bytes stay about 1.1 KB a player a frame. The fixed 2.7 ms is the comparison of the whole world, paid once whatever the player count | Fixed in PI-12: the comparison looks only at what the revision log names |
| Physics with players' characters | 1 to 64 | Yes | 1.85 → 2.26 ms | Nothing now |
| Joining | 1 to 64 at once | Yes | All in within 4 to 6 frames; the snapshot grows 171 → 239 KB | Nothing now |
| Scripted and character rays (`physics::query`) | 10k to 100k still parts (PI-8) | Linear in all parts | Every ray goes through every part in the Workspace: `candidates_at` visits each kept entry, checks its revision and tests its bounding ball (about 110 instructions a part a ray, from callgrind). One player character's two rays a frame cost 2.55 ms at 100,000 parts; a hundred NPCs walking would cost a hundred times that | **Fixed in PI-17** (container): the bounds are kept in a ball tree refit from the World's revision log; one character's rays at 100,000 still parts 2.43 → 0.020 ms. A Workspace where more than one part in eight moved walks as before |
| Physics sync with nothing moving | 10k to 100k anchored parts (PI-8) | Linear in all parts | `Physics::sync_changes` looks at every part's revision every frame to find what changed (about 65 instructions a part, 2.39 ms at 100,000) | **Fixed in PI-17** (container): the sync looks only at what `World::revised_since` names, 2.29 → 0.046 ms at 100,000 still parts; more than one part in eight revised walks every part as before |

## Summary of statuses

Most of what the brief lists is built and measured: culling, levels of detail and their generation, instancing, GPU skinning and particles, tiled lights, shadow cascades with turns, caster culling and kept lamp shadows, render scale with FSR 1, TAA, budgets for GPU memory, background loading, cooked textures, streaming with interest management, delta replication, prediction, the headless server, bots, `--bench` with lows and percentiles and the regression check. The real gaps are smaller and more specific: no dynamic resolution (since PI-4: built), no saved profiler reports, no server rate control or hosting numbers for CPU and memory, no Performance Advisor (since PI-5: built), terrain chunks as separate draws, partition re-splits and teleport spikes in streaming worlds, and stress scenes for lights, particles, triangles, characters and clients at scale. The roadmap in [README.md](README.md) takes them in that order of evidence.
