# Performance and scalability initiative

Paul's brief of 2026-11-28 ("Comprehensive Performance Optimization and Scalability Initiative", 29 sections): audit the whole engine, write an implementation matrix and a roadmap, then implement the justified improvements in dependency order, measured before and after, without lowering the picture, breaking projects or redoing what exists.

This folder is the initiative's persistent record. A later session continues from **Progress** below without repeating the audit.

| File | What it holds |
|---|---|
| [matrix.md](matrix.md) | The audit: every feature the brief names, its status (codes 1 to 7), source files, limits, bottlenecks, proposal, benefit, complexity, dependencies, testing and priority |
| [baselines.md](baselines.md) | The baselines the work is measured against, verified against the repository, and what is still to be measured |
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

## Roadmap

Ordered by dependency and by what the audit measured, not by the brief's phase numbers. "Where" says which machine can verify it: the cloud container (4 vCPU, lavapipe, no real GPU) verifies CPU, server, editor logic and correctness; GPU timings need the owner's desktop through the realism thread's paste.

| ID | Item | Brief phase | Why now | Where | Status |
|---|---|---|---|---|---|
| PI-0 | This audit, matrix, roadmap and baselines | 0 | Everything else hangs off it | — | Merged (#462) |
| PI-1 | Dedicated server: simulation rate (`--tick-rate`), a lower rate while nobody is connected (`--idle-tick-rate`), and hosting numbers in `--stats` (process CPU, memory, per-player bandwidth, replication time, spikes) | 14 | Server density is the commercial strategy; today every server runs 60 frames a second whether anyone plays, and `--stats` has no CPU or memory | Cloud | Done (PR after #462) |
| PI-2 | Profiler capture and report: record a span of Play, export JSON and Markdown (average, median, 1% and 0.1% lows, spread, CPU and GPU frame, frame steps, per-pass GPU, bound), compare two reports | 1 | The editor Profiler shows live numbers only; nothing can be saved, shared or compared | Cloud | Planned |
| PI-3 | Persistent pipeline cache (wgpu `PipelineCache` where the backend has one, Vulkan) with a cold and warm startup measurement | 11 | Built-in pipelines compile at every start; there is no disk cache | Cloud (lavapipe has `VkPipelineCache`), then desktop | Planned |
| PI-4 | Dynamic resolution: an opt-in target frame time that moves the existing render scale (FSR 1 EASU and RCAS below 100%) between a minimum and a maximum from the GPU's own timestamps, with hysteresis; native results reported apart | 7 | Render scale exists but is fixed; no host adapts it | Cloud for logic, desktop for timing | Planned |
| PI-5 | Performance Advisor (editor): rules over the world and `RenderStats` (draw calls, missing levels of detail, dense meshes, oversized textures, shadow-casting lamps, unanchored still parts, expensive scripts, streaming off in a big world), each with evidence, severity, an estimate marked as one, a doc link, and a previewed, undoable fix where safe | 16 | Missing entirely; the building blocks (stats, LOD inspector, memory budget, script profiler) exist | Cloud | Planned |
| PI-6 | Terrain chunks drawn from one buffer per pass (1,400 of 4,345 draw calls in Desert Homestead) | 2, 3 | Measured; encoding is the frame thread's largest part | Cloud for correctness and CPU sections, desktop for timing | Planned |
| PI-7 | World streaming: split only the moved branches of the partition (12 ms at 51,000 parts today), and spread a teleport's Instance creation (14 ms of `replicate::create`) | 12, 14 | Measured spikes in the streaming world | Cloud | Planned |
| PI-8 | Stress scenes at scalable levels (Low, Mainstream, High) for the brief's table: entities, repeated meshes, lights, rigid bodies, characters, GPU particles, bot clients, through `axcenity-test --make-*` and `axcenity-bench-check` | 18 | S10k, crowd, streaming and showcase exist; the rest don't | Cloud to build; timings per machine | Planned |
| PI-9 | Hardware report and presets: CPU cores and topology and system memory beside the existing `Capabilities`, used by the Graphics Benchmark's recommendation | 17 | The benchmark recommends from GPU time only | Cloud | Planned |
| PI-10 | Slim shadow instance stream (176 bytes copied, 88 read) | 5 | Measured byte counts; CPU copy per caster per cascade | Desktop for timing | Planned |
| PI-12 | Network send's cost with players: about 5 ms a frame for 8 players on S10k in the container (as much as physics), most of a busy server's frame | 14 | Measured in PI-1's bench; the largest server cost after physics | Cloud | Planned |
| PI-11 | TAA's `History::finish` keeps still items' transforms between frames (1.4 to 1.7 ms for 84,500 items) | 7 | Measured; **TAA is the realism thread's**: agree with it first | Cloud | Needs agreement |

Not planned, with the reason in [matrix.md](matrix.md): GPU-driven indirect drawing and GPU occlusion (Paul dropped GPU occlusion after it measured about nothing; fewer draws come first), mesh shaders, variable rate shading and async compute (not exposed by wgpu 30 on every supported backend), bindless resources (a rewrite of every material binding with no measurement showing binding changes as the limit), virtual shadow maps and virtualized geometry (no measurement shows the cascades and levels of detail as the limit), DLSS and XeSS (vendor SDKs under their own licences: only behind an optional plugin boundary, Paul's call), a centralized job system replacing rayon and the dedicated pools (no measured contention), a floating origin (f32 positions are 0.002 studs (under a millimetre) apart at 16,000 studs; measure jitter first).

## Progress

Updated with every PR of the initiative.

- **2026-11-28** PI-0 audit written at main `6801413` (after PR #461). Baselines verified against `benchmarks/cross-engine/homestead/results.md` (see [baselines.md](baselines.md)).
- **2026-11-29** PI-1: `--tick-rate` (10 to 240, 60 unless given) and `--idle-tick-rate` in `crates/server/src/rate.rs`; `--stats` gains process CPU (Linux), memory, spikes, idle share, the rate run and four step means (`crates/server/src/stats.rs`); `Network::is_hosting_nobody`. Measured in the container ([baselines.md](baselines.md#pi-1-dedicated-server-frame-rate)): with 16 bots 14.4% of a core at 60, 9.7% at 30, 8.2% at 20, bandwidth unchanged; idle small games about halve; S10k idle only 80 → 68% because physics keeps its 60 steps a second. Found: an idle physics-heavy world costs its physics whatever the rate, and Network send is about 5 ms a frame with 8 players on S10k (PI-12).
- **Open from PI-1**: pausing an empty server altogether (no frames while nobody is connected) would save nearly all of an idle server's CPU, but it stops game time, which changes what a game's scripts see: a design decision, offered to Paul, not built.
- **Current**: PI-2 (profiler capture and report).
- **Next steps, exactly**: PI-2 in `crates/editor/src/profiler.rs` (`Profiler::record_game`, `Summary`): keep each Play frame's `FrameCost` and GPU time in a capture while Record is on, then write `BenchRun::json`-shaped JSON and a Markdown report through `core::bench` (one set of numbers with `--bench`), and a compare view of two reports.
