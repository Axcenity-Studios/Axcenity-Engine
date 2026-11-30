# Fourteen techniques: what exists, and whether each is justified here

PI-14 of the [performance initiative](README.md). Paul's approval of 2026-11-29 asked for each technique below: does it exist, does an equivalent exist, is it justified, and does it offer a measurable benefit here. Written 2026-11-29 from the source, the [matrix](matrix.md), [rendering/performance.md](../../rendering/performance.md) and the accepted ADRs. Nothing on this page was timed for it: every number is from the record it links. Where no measurement exists, the page says so instead of guessing a gain.

**The rule each verdict follows** (the brief's and Paul's): don't build or rewrite a system unless profiling shows a real limit that it removes. A technique is **justified** here only when a measured cost on a scene we care about (Desert Homestead, Overgrown Street, the streaming world, the stress scenes of PI-8) is mostly the thing it removes.

## Summary

| Technique | Exists | Equivalent here | Justified now | Measured benefit | What would change the verdict |
|---|---|---|---|---|---|
| GPU-generated indirect draws | No | Instancing by mesh and material, encoding on several threads | No | None measured; encoding is 1.15 ms of Desert Homestead's frame thread | Encoding still the frame thread's limit after PI-6 cuts terrain draws |
| GPU-driven visibility and compaction | No (built once, dropped) | CPU frustum culling per cluster and item, caster culling | No | Built on `perf/occlusion-culling`: saved about nothing | A scene whose GPU time is mostly hidden items |
| HZB occlusion | No (dropped by Paul 2026-11-28) | Depth prepass (with ambient occlusion), `occlusion_probe.rs` | No | At most 1.9 ms GPU in its own best-case scene, and it costs more than that at Low | Same as above |
| Bindless, descriptor indexing | No | 16 textures a material bind group, pipeline-first draw order | No | No measurement shows binding changes as a limit | A profile with bind changes on top after PI-6 |
| Clustered lighting | Tiled (2D Forward+), not clustered | Tiled lights: 1,024 lamps, 64 a tile | Not yet measured | Unknown: no scene of 1,000 lamps exists | PI-8's lights scene shows tiles overfull in depth |
| Central dependency-aware job scheduling | No | rayon's pool, physics' pool, loading workers, navmesh worker, upload thread | No | No measured contention or oversubscription | PI-8 on a 4-core machine shows pools fighting |
| Automatic mesh LOD generation | Yes | `meshopt` simplification at import, cached (L2); tree LODs | Done | Measured in L2 and the foliage work | — |
| Hierarchical LOD | Partial | Tree stand-ins (far cascade, ray scene), ray groups by ground square, plant clusters | Not yet | Stand-ins and clusters measured; no city scene exists to measure building proxies | PI-8's city scene shows far buildings' draws or triangles on top |
| Texture mip residency streaming | Partial | Texture budget drops least recently drawn mips (ADR-0051) | Not yet | The budget check costs about 0.2 ms; no scene shows the budget picking wrongly | PI-8's asset scene shows visible textures losing mips |
| Async compute | No | — | Can't today | — | wgpu exposing more than one queue on every backend we ship |
| Variable rate shading | No | Render scale, dynamic resolution (PI-4), FSR 1 | Can't today | — | wgpu exposing VRS on every backend we ship |
| Meshlets, mesh shaders | No | Instancing, LODs, clusters for culling | No | Cutting big meshes into spatial clusters was tried and not kept | wgpu mesh shaders stable on every backend, and a triangle-bound scene |
| Render graph resource aliasing | No | `FrameTargets`: targets made only while a feature is on, freed with it | No (ADR-0009) | No measurement shows target memory as a limit | GPU memory by kind showing frame targets crowding the budgets |
| Data-oriented ECS | No | Generational arena, class and tag index (ADR-0002, M2) | No | — | A measured per-Instance walk that an index or cache can't fix |

**In short**: one technique is done (automatic LOD), three exist in part (hierarchical LOD, mip residency, and tiled lights as the forerunner of clustered), and two can't be used on every backend we ship today (async compute, VRS). The other eight are not justified by any measurement so far, and three of those have a named PI-8 scene that will settle them. The two that need a stress scene first, clustered lighting and HLOD, are the most likely to change.

## Each technique

### 1. GPU-generated indirect draws (and multi-draw indirect)

- **Exists**: no. Every draw is a direct `draw_indexed` with an instance range ([matrix](matrix.md), "Indirect and multi-draw indirect drawing").
- **Equivalent**: items with the same mesh and material are drawn as one instanced draw (batches in `RenderStats`); plants come in clusters whose bounds the renderer tests before their items (`renderer/clusters.rs`); the frame is recorded into several encoders on rayon (`renderer/encoders.rs`), which took `finish` off one thread.
- **Justified**: no. Desert Homestead's 3,650 draws cost about 1.15 ms of the frame thread to encode; the GPU culling built for occlusion (which would feed indirect draws) saved about nothing. The cheaper lever is fewer draws: PI-6 batches terrain pieces.
- **Measurable benefit**: none measured. Reconsider if encoding is still the frame thread's largest section after PI-6.

### 2. GPU-driven visibility and compaction

- **Exists**: no. It was built on `perf/occlusion-culling` (a compute pass that culls and compacts instances) and measured about nothing; Paul dropped it on 2026-11-28.
- **Equivalent**: CPU frustum culling per cluster then per item, shadow caster culling per cascade (casters outside a cascade's reach or too small to matter), and cascades updated in turns.
- **Justified**: no. Where it was measured, hidden items' pixels already fail the depth test; what they cost is vertices, and the CPU cull is not the frame thread's limit in Desert Homestead.
- **Measurable benefit**: measured, about zero. See [rendering/performance.md](../../rendering/performance.md#texture-budget-and-occlusion-culling-graphics-phase-15).

### 3. Hierarchical-Z (HZB) occlusion

- **Exists**: no.
- **Equivalent**: the depth and normal prepass (drawn while ambient occlusion is on) already makes hidden pixels cheap; `occlusion_probe.rs` measures what an occlusion test would hide (5 to 10% of items in Overgrown Street).
- **Justified**: no. Its own best-case scene (`bench_2000_mesh_parts_behind_a_wall`) shows it would save at most 1.9 ms of GPU, not the shadow time, since camera occlusion doesn't cull casters. It would need a depth pass of its own at Low (the preset for weak GPUs, which has no prepass) and a readback one or two frames old, which pops items in for those frames.
- **Measurable benefit**: bounded by measurement at 1.9 ms GPU in a scene built to favour it, less than it costs. Revisit only if a measured scene's prepass and scene time is mostly hidden items.

### 4. Bindless textures and descriptor indexing

- **Exists**: no. The item shader binds 16 textures, wgpu's default limit (`crates/render/CLAUDE.md`).
- **Equivalent**: draws are ordered pipeline first, then material, so bind group changes follow material changes only; a material's textures share one bind group.
- **Justified**: no. It would rewrite every material binding and every shader's inputs, and `binding_array` with non-uniform indexing isn't on every adapter we support. No profile shows bind group changes as the limit.
- **Measurable benefit**: none measured.

### 5. Clustered lighting

- **Exists**: tiled lighting (2D Forward+), not clustered (3D, with depth slices). `renderer/lighting.rs` keeps the nearest 1,024 lamps (`MAX_LIGHTS`), sorts them into screen tiles of 32 pixels or more (at most 9,216 tiles), and each tile lists up to 64 (`LIGHTS_PER_TILE`). Lamp shadow layers are kept by fingerprint (`lamp_shadows.rs`).
- **Equivalent**: the tiles are the equivalent. Clustering adds depth slices, so a tile that holds a near lamp and a far one doesn't shade every pixel with both.
- **Justified**: not yet known. No scene with hundreds of lamps along the view direction has been measured, so whether tiles overfill in depth is unmeasured.
- **Measurable benefit**: unknown. PI-8's lights scene (1,000 lamps) measures it; if pixels shade many lamps that don't reach their depth, clustering is the fix, and it changes only the light lists, not the materials.

### 6. Centralized, dependency-aware job scheduling

- **Exists**: no central scheduler. Work runs on rayon's global pool (frame planning, encoders, terrain, snow caps, cooking), physics' own pool (`physics/src/threads.rs`), the asset loading workers (`assets/src/loading.rs`), the navmesh worker and the background upload thread. The frame's order is fixed by the shared schedule (ADR-0006).
- **Equivalent**: each pool sizes itself from `available_parallelism`; the schedule's steps are its dependencies.
- **Justified**: no. Nothing measured shows contention or oversubscription; the frame thread's limit is work on it, not waits on pools.
- **Measurable benefit**: none measured. PI-8 measures the pools together on a 4-core machine; a job graph is worth it only if that shows pools fighting for cores in the same frame.

### 7. Automatic mesh LOD generation

- **Exists**: yes. Imported meshes get cached simpler copies through `meshopt` (vendored, L2); trees get their own LODs (#449 to #460). The Performance Advisor (PI-5) names models whose detailed meshes have no simpler copy.
- **Justified and measured**: done; see L2's and the foliage work's records.

### 8. Hierarchical LOD

- **Exists**: in part. Trees have stand-ins in the far cascade and the ray traced scene (`STAND_IN_LEVEL`, #460); ray groups merge small still items per ground square; painted plants come in clusters with one bound each.
- **Missing**: a merged proxy for a group of buildings or a whole Model far away.
- **Justified**: not yet. Building it needs a scene where far groups' draws or triangles are the cost; none exists.
- **Measurable benefit**: the parts that exist were measured (plants by the cluster: Desert Homestead's frame thread 18.52 → 16.45 ms over its fifteen sections, 51 → 57 frames a second in the still view, [rendering/performance.md](../../rendering/performance.md#plants-by-the-cluster-and-the-audits-second-round-desert-homestead)). PI-8's city scene measures the rest before anything is built.

### 9. Texture mip residency streaming

- **Exists**: in part. The texture budget (ADR-0051, `renderer/texture_budget.rs`) drops the least recently drawn textures' top mips when it is over, and brings them back when there is room.
- **Missing**: choosing mips by how big each texture shows on screen (feedback or UV-derivative based residency).
- **Justified**: not yet. The budget's check costs about 0.2 ms, and no scene has shown it dropping mips that are on screen up close.
- **Measurable benefit**: unknown. PI-8's asset streaming scene measures it.

### 10. Async compute

- **Exists**: no.
- **Why not**: wgpu 30 exposes one queue per device on every backend we ship. Compute passes (GPU particles, grass, skinning, probe relighting) run in order on that queue.
- **Justified**: can't be today. It becomes a question when wgpu exposes more queues on DX12 and Vulkan both, and then only for a pass that a GPU timeline shows leaving the GPU idle.

### 11. Variable rate shading

- **Exists**: no.
- **Why not**: wgpu 30 has no VRS on any backend.
- **Equivalent**: render scale, dynamic resolution (PI-4) and FSR 1 lower shading cost for the whole frame.
- **Justified**: can't be today.

### 12. Meshlets and mesh shaders

- **Exists**: no.
- **Why not**: wgpu's mesh shader support is experimental and not on every backend. The nearest experiment, cutting big meshes into spatial clusters so cascades cull pieces, took the first cascade from 2.35 to 1.76 M triangles but was not kept ([rendering/performance.md](../../rendering/performance.md)).
- **Justified**: no. No measured scene is limited by triangles that a finer cull would remove.

### 13. Render graph resource aliasing

- **Exists**: no. ADR-0009 (accepted, reaffirmed 2026-11-10) keeps passes in a fixed, readable order without a render graph.
- **Equivalent**: `FrameTargets` makes a target only while its feature is on and frees it when the feature goes, and GPU memory by kind is in `RenderStats`.
- **Justified**: no, while ADR-0009 stands. Aliasing saves memory, and no measurement shows frame targets crowding the budgets.

### 14. Data-oriented ECS

- **Exists**: no. ADR-0002 keeps Instances in a generational arena.
- **Equivalent**: the class and tag index (M2) answers "find all X"; motion revisions and change logs (the streaming partition's patch, PI-7) let systems skip what didn't change.
- **Justified**: no. Where a per-Instance walk was the limit, an index or a change log fixed it without a new storage model (PI-7's patched partition: about 0.02 ms to refresh after a tree edit at 50,000 parts, PI-13's [scaling run](baselines.md#pi-13-scalability-limits)).

## What this page asks for next

- **PI-8**: the lights scene (clustered lighting), the city scene (HLOD), the asset streaming scene (mip residency) and the 4-core run (job scheduling).
- **PI-6**: terrain batching, after which encoding's share of the frame thread decides indirect draws.
- Nothing here is built on this page's say alone: each "what would change the verdict" is a measurement first.
