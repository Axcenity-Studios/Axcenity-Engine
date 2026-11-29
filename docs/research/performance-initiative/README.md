# Performance and scalability initiative

Paul's brief of 2026-11-28 ("Comprehensive Performance Optimization and Scalability Initiative", 29 sections): audit the whole engine, write an implementation matrix and a roadmap, then implement the justified improvements in dependency order, measured before and after, without lowering the picture, breaking projects or redoing what exists.

This folder is the initiative's persistent record. A later session continues from **Progress** below without repeating the audit.

| File | What it holds |
|---|---|
| [matrix.md](matrix.md) | The audit: every feature the brief names, its status (codes 1 to 7), source files, limits, bottlenecks, proposal, benefit, complexity, dependencies, testing and priority |
| [baselines.md](baselines.md) | The baselines the work is measured against, verified against the repository, and what is still to be measured |
| [benchmark-requests.md](benchmark-requests.md) | The form for asking the realism thread for a desktop GPU run, and the open requests (R1 to R3: Homestead at 720p, 4K and a matched 1440p) |
| This file | Rules, ownership, the roadmap (PI items in merge order) and progress |

## Rules this work follows

- The brief's sections 2, 23, 24 and 25: no silent quality loss, no fabricated or cherry-picked numbers, measure before and after with the same command on the same machine, investigate regressions over 3% median, 5% 1% low or 5% memory.
- Paul's standing rules: PRs open in the order they merge; local tests for significant changes (GitHub Actions runs only for release tags); no new auto-triggered workflow; no secrets; correctness before features; no infrastructure before it is needed ([development policy](../../development-policy.md)).
- Accepted decisions are kept, not reopened: no ECS ([ADR-0002](../../../wiki/Architecture/Architecture-Decisions/ADR-0002-Instance-Tree-In-A-Generational-Arena.md)), no render graph yet ([ADR-0009](../../../wiki/Architecture/Architecture-Decisions/ADR-0009-No-Render-Graph-Yet.md)), budgets for kept meshes and textures (ADR-0051), frame overlap (ADR-0052), and Paul's own calls: GPU occlusion culling built and **dropped** 2026-11-28 (saved about nothing; branch `perf/occlusion-culling` kept), MSAA stays the Ultra default until RP7, probe GI on at Ultra only within 1.5 ms at native 1440p (D1).
- Ask Paul only for the brief's section 27 cases: a breaking architectural change, lost project compatibility, a licensing concern, a destructive step, a substantial new dependency, an unresolved regression that needs a trade-off, or hardware that isn't available.

## Who owns what

Agreed 2026-11-28 with the thread "Match Unity performance and realistic lighting" (the realism pass, RP1 to RP11):

- **That thread**: contact shadows and AO (RP1), probe GI and its update cost and the 1.5 ms D1 rule (RP2), materials (RP3), terrain macro variation, runtime reflection probe and aerial perspective (RP4 to RP6), TAA against MSAA (RP7), leaf translucency, auto exposure, anisotropic filtering (RP8 to RP10), the VRAM breakdown (RP11), and **every pinned GPU benchmark on the owner's Fedora desktop** (one at a time). Its files (message it before touching them): `ssao.wgsl`, `lighting.wgsl`, `renderer/occlusion.rs`, `renderer/ray_ao.rs`, `renderer/types.rs`, `renderer/lighting.rs`'s frame uniform, `scene.rs`'s occlusion stand-in and material sampler, `realtime_gi.rs`, `light_probes.rs`, `ray_gi*`.
- **This initiative**: profiling and reports, regression tooling, dynamic resolution, CPU-side culling, levels of detail and instancing, shadow caching, threading, memory and streaming budgets, shader and pipeline caches, the dedicated server and networking, editor responsiveness, the Performance Advisor, hardware detection and presets, stress scenes.

## Paul's approval (2026-11-29)

Paul approved the audit, the direction and the ownership split on 2026-11-29 00:55Z, and asked that "implemented" not be taken for "optimized, scalable and production-ready". What that adds:

- **Limits, not existence**: measure where existing systems stop scaling (frustum and occlusion culling, LOD selection and transitions, instancing, cascade scheduling, GPU memory budgets, asset and world streaming, interest management, delta replication, anti-aliasing and upscaling), and rewrite one only when profiling shows a real limit (PI-13).
- **Reports everywhere**: JSON, CSV and readable summaries with hardware, driver, engine version, Git commit, graphics settings and scene, made the same way by the editor and the command-line benchmarks, with regression detection (PI-2, PI-2b).
- **Server**: minimum and maximum rates, immediate wake on a connection or a server event, scheduled events and simulation time correct across rate changes, tick percentiles and overruns, replication work, long-run memory and machine-readable metrics (PI-1b).
- **Pipeline cache**: approved with **one checked `unsafe` call** (`wgpu::Device::create_pipeline_cache`, Paul's decision 2026-11-29 01:03Z): invalidation by GPU, driver, engine and shader version, corrupt caches rejected and rebuilt, safe writes, a size limit, hit and miss counts, several editors at once; cold start, warm start, first scene and in-play compiles timed apart (PI-3).
- **Streaming and teleport spikes are high priority**, measured by worst frame, not average (PI-7).
- The Performance Advisor is to be a major feature: evidence first, measured problems kept apart from heuristic advice, no promised gains that weren't measured (PI-5).
- A shared benchmark request format for the realism thread's desktop runs, and GPU results marked **pending** until measured (PI-15, [benchmark-requests.md](benchmark-requests.md)).
- The status of fourteen named techniques (GPU-generated draws, HZB, bindless, clustered lighting, a job graph, automatic LOD, HLOD, mip streaming, async compute, VRS, meshlets, render graph aliasing, ECS) documented with whether each is justified here (PI-14).

## Roadmap

Ordered by dependency and by what the audit measured, not by the brief's phase numbers. "Where" says which machine can verify it: the cloud container (4 vCPU, lavapipe, no real GPU) verifies CPU, server, editor logic and correctness; GPU timings need the owner's desktop through the realism thread's paste.

| ID | Item | Brief phase | Why now | Where | Status |
|---|---|---|---|---|---|
| PI-0 | This audit, matrix, roadmap and baselines | 0 | Everything else hangs off it | — | Merged (#462) |
| PI-1 | Dedicated server: simulation rate (`--tick-rate`), a lower rate while nobody is connected (`--idle-tick-rate`), and hosting numbers in `--stats` (process CPU, memory, per-player bandwidth, replication time, spikes) | 14 | Server density is the commercial strategy; today every server runs 60 frames a second whether anyone plays, and `--stats` has no CPU or memory | Cloud | Done (#463) |
| PI-2 | Profiler capture and report: record a span of Play, export JSON and Markdown (average, median, 1% and 0.1% lows, spread, CPU and GPU frame, frame steps, per-pass GPU, bound), compare two reports | 1 | The editor Profiler shows live numbers only; nothing can be saved, shared or compared | Cloud | Done (PR after #463) |
| PI-2b | Reports from every host: the report moves to `core::bench` so `--bench` on the player, test runner and server writes the same JSON, CSV and Markdown as the editor; hardware and driver, Git commit, graphics settings and scene in each; `axcenity-bench-check` compares two reports with the same thresholds | 1 | Paul's 2026-11-29 list; one format for every measurement | Cloud | Next |
| PI-1b | Server rates, second part: immediate wake when a packet or a scheduled event arrives (no waiting out an idle frame), game time correct across a rate change, tick percentiles and overruns, replication work, memory over hours, a metrics line for hosting tools | 14 | Paul's 2026-11-29 list | Cloud | Planned |
| PI-3 | Persistent pipeline cache (wgpu `PipelineCache` where the backend has one, Vulkan) with a cold and warm startup measurement | 11 | Built-in pipelines compile at every start; there is no disk cache. Approved with one checked `unsafe` call | Cloud (lavapipe has `VkPipelineCache`), then desktop | Planned |
| PI-4 | Dynamic resolution: an opt-in target frame time that moves the existing render scale (FSR 1 EASU and RCAS below 100%) between a minimum and a maximum from the GPU's own timestamps, with hysteresis; native results reported apart | 7 | Render scale exists but is fixed; no host adapts it | Cloud for logic, desktop for timing | Planned |
| PI-5 | Performance Advisor (editor): rules over the world and `RenderStats` (draw calls, missing levels of detail, dense meshes, oversized textures, shadow-casting lamps, unanchored still parts, expensive scripts, streaming off in a big world), each with evidence, severity, an estimate marked as one, a doc link, and a previewed, undoable fix where safe | 16 | Missing entirely; the building blocks (stats, LOD inspector, memory budget, script profiler) exist | Cloud | Planned |
| PI-6 | Terrain chunks drawn from one buffer per pass (1,400 of 4,345 draw calls in Desert Homestead) | 2, 3 | Measured; encoding is the frame thread's largest part | Cloud for correctness and CPU sections, desktop for timing | Planned |
| PI-7 | World streaming: split only the moved branches of the partition (12 ms at 51,000 parts today), and spread a teleport's Instance creation (14 ms of `replicate::create`) | 12, 14 | Measured spikes in the streaming world; **high priority** (Paul 2026-11-29): worst frames, upload and compile stalls, activation, prediction and teleport preloading | Cloud | Planned |
| PI-8 | Stress scenes at scalable levels (Low, Mainstream, High) for the brief's table: entities, repeated meshes, lights, rigid bodies, characters, GPU particles, bot clients, through `axcenity-test --make-*` and `axcenity-bench-check` | 18 | S10k, crowd, streaming and showcase exist; the rest don't | Cloud to build; timings per machine | Planned |
| PI-9 | Hardware report and presets: CPU cores and topology and system memory beside the existing `Capabilities`, used by the Graphics Benchmark's recommendation | 17 | The benchmark recommends from GPU time only | Cloud | Planned |
| PI-10 | Slim shadow instance stream (176 bytes copied, 88 read) | 5 | Measured byte counts; CPU copy per caster per cascade | Desktop for timing | Planned |
| PI-12 | Network send's cost with players: about 5 ms a frame for 8 players on S10k in the container (as much as physics), most of a busy server's frame | 14 | Measured in PI-1's bench; the largest server cost after physics | Cloud | Planned |
| PI-13 | Scalability limits of what exists: each system above stepped up in load until it stops scaling, the limit and its cause recorded in [matrix.md](matrix.md) | 1 to 14 | Paul 2026-11-29: implemented is not production-ready | Cloud, desktop for GPU | Planned |
| PI-14 | Fourteen named techniques: exists, an equivalent exists, justified, measurable benefit here | 0 | Paul 2026-11-29 | — | Planned |
| PI-15 | A benchmark request format for desktop runs through the realism thread | 22 | Paul 2026-11-29 | — | Done (this PR) |
| PI-11 | TAA's `History::finish` keeps still items' transforms between frames (1.4 to 1.7 ms for 84,500 items) | 7 | Measured; **TAA is the realism thread's**: agree with it first | Cloud | Needs agreement |

Not planned, with the reason in [matrix.md](matrix.md): GPU-driven indirect drawing and GPU occlusion (Paul dropped GPU occlusion after it measured about nothing; fewer draws come first), mesh shaders, variable rate shading and async compute (not exposed by wgpu 30 on every supported backend), bindless resources (a rewrite of every material binding with no measurement showing binding changes as the limit), virtual shadow maps and virtualized geometry (no measurement shows the cascades and levels of detail as the limit), DLSS and XeSS (vendor SDKs under their own licences: only behind an optional plugin boundary, Paul's call), a centralized job system replacing rayon and the dedicated pools (no measured contention), a floating origin (f32 positions are 0.002 studs (under a millimetre) apart at 16,000 studs; measure jitter first).

## Progress

Updated with every PR of the initiative.

- **2026-11-28** PI-0 audit written at main `6801413` (after PR #461). Baselines verified against `benchmarks/cross-engine/homestead/results.md` (see [baselines.md](baselines.md)).
- **2026-11-29** PI-1: `--tick-rate` (10 to 240, 60 unless given) and `--idle-tick-rate` in `crates/server/src/rate.rs`; `--stats` gains process CPU (Linux), memory, spikes, idle share, the rate run and four step means (`crates/server/src/stats.rs`); `Network::is_hosting_nobody`. Measured in the container ([baselines.md](baselines.md#pi-1-dedicated-server-frame-rate)): with 16 bots 14.4% of a core at 60, 9.7% at 30, 8.2% at 20, bandwidth unchanged; idle small games about halve; S10k idle only 80 → 68% because physics keeps its 60 steps a second. Found: an idle physics-heavy world costs its physics whatever the rate, and Network send is about 5 ms a frame with 8 players on S10k (PI-12).
- **Open from PI-1**: pausing an empty server altogether (no frames while nobody is connected) would save nearly all of an idle server's CPU, but it stops game time, which changes what a game's scripts see: a design decision, offered to Paul, not built.
- **2026-11-29** PI-2: the Profiler's **Reports** tab (`crates/editor/src/profiler/capture.rs`, `reports.rs`). Record keeps every Play frame (CPU frame, GPU frame and passes, frame steps, draws, memory; at most 36,000 frames) until Stop recording or Stop, then saves `<project>/.axcenity/profiles/<YYYY-MM-DD HH-MM-SS>.json` and `.md`: frame rate average, median, 1% and 0.1% lows, frame time spread and p99, CPU and GPU frame, each step and pass, draws, memory, bound. The tab compares any two reports with the initiative's thresholds (median frame rate 3% lower, a low 5% lower or memory 5% higher is a regression) and exports the comparison as Markdown. Tested by `profiler::capture` unit tests; the numbers are the ones `core::bench::FramePacing` gives `--bench`.
- **Current**: PI-3 (shader and pipeline cache: measure cold and warm starts first).
- **Next steps, exactly**: PI-3: time "graphics pipelines ready in {} ms" (`crates/render/src/renderer.rs`) with `MESA_SHADER_CACHE_DISABLE=true` and without, on Homestead and S10k. wgpu's own pipeline cache is `unsafe` and Vulkan only, so if the driver's cache already covers warm starts the item is status 7 (not needed); if not, ask Paul about an `unsafe` exception. Then PI-4 dynamic resolution.
