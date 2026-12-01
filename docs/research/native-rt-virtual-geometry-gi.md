# Native ray tracing, virtual geometry and GI: evaluation (2026-12-01)

Paul's question (2026-12-01): wgpu may lack stronger features (ray tracing, virtualized geometry, global illumination). Look at wgpu's own ray tracing and experimental extensions, a native Vulkan ray tracing subsystem through `ash`, hybrid ray tracing, meshoptimizer, clustered geometry, GPU-driven LOD and indirect drawing, DDGI, RTXGI, SDFGI and voxel GI. Say which would help, add the ones that are solid, and integrate only code whose licence is compatible with Apache-2.0.

This page checks each item against what Axcenity already has, wgpu 30.0.2's source (the version in `Cargo.lock` is 30.0.1; 30.0.2 is the newest on crates.io and changes nothing below), the earlier records it links, and the licences. It ends with what was built and measured.

**Short answer.** Most of what was asked for already exists, built on wgpu 30's inline ray queries, and is portable to DX12, Vulkan and Metal. A native Vulkan path would only run on one of the three backends Axcenity ships, and wouldn't run on Windows' default (DX12). RTXGI can't be used: its licence forbids open-source use. SDFGI and voxel GI would add a second scene representation for what probe GI already does. Two changes were clearly worth it and were built behind switches: **BLAS compaction** (planned in RT0 and never landed) and **meshoptimizer's vertex cache order** for imported models.

## Summary

| Asked for | Already in Axcenity | Verdict | Licence | Portability |
|---|---|---|---|---|
| wgpu ray tracing and experimental extensions | Ray queries for sun and lamp shadows, AO, reflections, probe GI, fog shafts, water reflections, the Path Traced view (RT0–RT5, LE1–LE7, RL1–RL4) | Keep. **Add BLAS compaction** (wgpu 30 has it on all three backends) | wgpu: MIT or Apache-2.0 | Ray queries on DX12, Vulkan and Metal (macOS 15+). RT pipelines Vulkan only |
| Native Vulkan RT through `ash` | — | **No** | ash: MIT or Apache-2.0 (already in `Cargo.lock` through wgpu-hal) | Vulkan only: not DX12 (Windows' default), not Metal |
| Hybrid ray tracing | Raster renderer with ray-traced shadows, AO, reflections and GI, each optional with quality levels | Already done. Remaining gaps are on existing roadmaps (EA02-09 denoiser, EA02-16 TAA note) | — | — |
| meshoptimizer | Simplification for automatic LODs (L2, `assets/src/model/lod.rs`) | **Add vertex cache order** at import. Meshlet building: not now | MIT (vendored through `meshopt`, MIT OR Apache-2.0) | CPU only, every platform |
| Clustered geometry | Plant clusters, ray groups by ground square, cluster bounds culling (`renderer/clusters.rs`) | Meshlets: **not now** (no measured triangle-bound scene; PI-14 #12) | — | Mesh shaders now exist in wgpu 30 on DX12, Vulkan and Metal, but not on GLES/Android-class GPUs |
| GPU-driven LOD | CPU LOD by screen size with hysteresis and cross-fades (`renderer/lod.rs`), meshopt LODs, tree stand-ins | **Not now**: built once as GPU culling and measured about zero (PI-14 #2–3) | — | — |
| Indirect drawing | Grass is GPU-placed and indirect-drawn (`renderer/grass.rs`) | **Not now** for items (encoding is 1.15 ms of Homestead's frame thread; PI-14 #1). EA02-14 (persistent instance ranges) is the planned step | — | `multi_draw_indexed_indirect_count`: DX12, Vulkan; not Metal or GLES |
| DDGI | Ray-traced probe GI (RT2), camera cascades, multi-bounce, inside-wall flags, GPU relighting (RP2), software-traced fallback (RL3) | Exists. The one DDGI piece missing is **probe visibility** (depth moments): recommended next, gated on leaks | DDGI paper: algorithm, own code | Every compute-capable GPU (RL3) |
| RTXGI | — | **Excluded by licence** | NVIDIA RTX SDKs License: forbids use that makes the SDK subject to an open-source licence | NVIDIA SDK, DX12/Vulkan |
| SDFGI | — | **No** | Godot's (MIT) would be compatible | Second scene representation |
| Voxel GI | — | **No** | Godot's VoxelGI (MIT) would be compatible | Second scene representation, voxelized every change |

## Ray tracing

### What wgpu 30 offers

Read from the wgpu-types, wgpu-hal and wgpu-core 30.0.2 sources (`features.rs`, `dx12/adapter.rs`, `vulkan/adapter.rs`, `metal/adapter.rs`, `command/ray_tracing.rs`).

| Feature | DX12 | Vulkan | Metal | Used by Axcenity |
|---|---|---|---|---|
| `EXPERIMENTAL_RAY_QUERY` (BLAS, TLAS, ray queries in any stage) | Tier 1.1, SM 6.5 | `VK_KHR_ray_query` | macOS 15 / iOS 18 | Yes: every RT effect |
| BLAS compaction (`Blas::prepare_compaction_async`, `Queue::compact_blas`) | Yes | Yes | Yes | **No until this change**, although RT0's plan said "compacted" |
| `EXPERIMENTAL_RAY_TRACING_PIPELINES` (ray generation, hit, miss shaders) | No | Yes | No ("unsupported") | No |
| `EXPERIMENTAL_RAY_HIT_VERTEX_RETURN` | No | Yes | No | No: hits read their own tables |
| `ACCELERATION_STRUCTURE_BINDING_ARRAY` | Yes | Yes | No | No |
| BLAS/TLAS refit (`PreferUpdate`) | Falls back to a rebuild ("only rebuild is implemented") | Same | Same | Posed and bent copies are rebuilt |
| `EXPERIMENTAL_MESH_SHADER` | Mesh shader tier | `VK_EXT_mesh_shader` | Yes | No |

What changed since the 2026-11-12 research ([hardware-ray-tracing.md](hardware-ray-tracing.md)): mesh shaders now exist on all three desktop backends (still experimental, and not on GLES). Ray tracing pipelines are still Vulkan only; refit is still missing.

### A native Vulkan subsystem through `ash`

What it would add over wgpu's ray queries:

- Ray tracing pipelines with shader binding tables (a hit shader per material, any-hit shaders for alpha testing). Axcenity already alpha-tests through candidate hits in a `rayQueryProceed` loop (`ray_cut_outs.wgsl`) and shades hits from per-slot tables; pipelines pay off mainly for many divergent materials in a path tracer.
- BLAS and TLAS refit. Posed characters and wind-bent plants are rebuilt every frame (Overgrown Street's acceleration structures cost 1.15 ms after half-rate bent bundles, PI-18 R12). A refit is typically cheaper than a build, but the remaining cost is mostly the CPU side and the per-frame rebuild of bent copies, which half-rate bundles already halved.
- Vendor extensions (opacity micromaps, shader execution reordering) on some GPUs.

What it would cost:

- **It runs on one backend.** Windows uses DX12 (`adapters.rs`; Vulkan measured 5–10% slower for rays on the RX 9070 XT). macOS and iOS have no Vulkan. A Vulkan-only feature would be off for most players on the primary platform.
- **A second renderer for rays.** It needs its own acceleration structures beside `RayScene` (or a hal escape hatch to share wgpu's), its own synchronisation with wgpu's frame (wgpu doesn't track external usage: barriers and semaphores by hand), its own shader toolchain for ray generation and hit stages, and `unsafe` on every call. The render crate allows two `unsafe` calls today.
- **No measured limit it removes.** RT passes are 0.25–0.3 ms a ray a pixel at 1440p; the open RT costs are the frame thread (ray scene preparation, PI-18) and denoising (EA02-09), neither of which a different API fixes.

**Verdict: no.** If refit becomes the limit, the narrower step is wgpu's `as_hal` interop for that one build on Vulkan and DX12 (both have refit in their native APIs), or upstreaming refit to wgpu. `ash` is MIT or Apache-2.0 and is already in the lockfile through wgpu-hal, so licensing would not be the obstacle.

### Hybrid ray tracing

This is what Axcenity already has: the forward+ raster renderer, with ray-traced sun and lamp shadows, AO, reflections and probe GI each optional, off at every preset, with quality levels and raster fallbacks (cascades, SSAO, screen-space reflections, baked and raster real-time probes). The open items are on existing roadmaps and are not repeated here: a temporal denoiser that doesn't rely on TAA (EA02-09), the TAA note when RT is on without it (EA02-16), and the frame-thread cost of the ray scene (PI-18).

### BLAS compaction (built)

A BLAS build must allocate for the worst case; once built, the driver can say how big it really is, and a copy into a buffer that size replaces it. Published figures put a compacted BLAS at about half the build size or less (RDNA4 about 48 bytes a triangle compacted, [hardware-ray-tracing.md](hardware-ray-tracing.md)). RT0's plan said BLASes would be compacted; the code never did.

What was built: each mesh's own BLAS is built with `ALLOW_COMPACTION`, asked for its compacted size the frame after its build is submitted, and swapped for the compacted copy when the driver is ready (up to 4 M triangles a frame); its items' TLAS instances are set again that frame. Still groups' BLASes are compacted too (added after the first PC run, below); bent bundles and posed copies are built again too often to be worth it and are left as they are. `AXCENITY_NO_BLAS_COMPACTION=1` turns it off. `RayTracingStats::meshes_compacted` counts them and the player's `--bench` reports it. Results: [Measured](#measured).

## Virtual geometry

### meshoptimizer

meshoptimizer (MIT, Arseny Kapoulkine) is already in the engine through the `meshopt` crate (MIT OR Apache-2.0), used for simplification (automatic LODs, L2) and Model Studio's Reduce. It also offers:

| Function | What for | Verdict |
|---|---|---|
| `optimize_vertex_cache` | Reorders triangles so neighbours share recently shaded corners | **Built** (below) |
| `optimize_vertex_fetch` | Reorders corners to follow the triangles | Not now: it renumbers corners, which blend shapes, skin weights, hidden-triangle masks and leaf-card data all index; overfetch on the repo's models is only 1.14 → 1.02 |
| `optimize_overdraw` | Reorders triangle clusters to draw front faces first | Not now: the depth prepass already makes hidden pixels cheap |
| Vertex and index codecs (`encode_vertex_buffer`) | Smaller cooked models on disk | Possible later for cooked models' size (EA04 asset scale); not a frame-time change |
| `build_meshlets` | Clusters of up to 64 corners and 124 triangles with bounds and cones | Only with a cluster renderer (below) |

**Vertex cache order (built).** Measured on the repository's own glTF models that load stand-alone (129,170 triangles, characters and garments): **ACMR 1.393 → 0.729** with a 16-entry cache, so a vertex shader runs about 48% fewer times for the same triangles. Every pass that draws a model's triangles gains: the prepass, each shadow cascade and lamp shadow layer, the scene pass and motion vectors. Shadow-map vertices were the largest single GPU cost in heavy scenes before culling (5.7 ms in the forest at Ultra). The order is applied once at import, after LODs are made, to every primitive of 64 or more triangles and to its simpler copies and stand-in; see-through (`Blend`) primitives keep their file's order. Triangles stay the same and face the same way. Cooked models are re-cooked automatically (the cooked stamp includes the loader's source hash) and `AXCENITY_NO_VERTEX_ORDER=1` turns it off, with cooked models made one way not read the other. Not covered: meshes built in the engine (terrain, Tree Studio trees, CSG), whose generators already emit in strip-like order, and leaf cards, which share no corners. Results: [Measured](#measured).

### Clustered geometry, GPU-driven LOD and indirect drawing

These are the parts of a Nanite-style renderer. Axcenity's records already cover them (performance initiative PI-14, [techniques.md](performance-initiative/techniques.md); engineering audit EA02, "Deliberately not recommended"):

- **GPU culling and compaction** was built (`perf/occlusion-culling`) and saved about nothing; HZB occlusion was capped at 1.9 ms GPU in a scene built to favour it, and Paul dropped it on 2026-11-28.
- **Indirect draws** for items: Desert Homestead's 3,650 draws take about 1.15 ms of the frame thread to encode. EA02-14 (P1) plans persistent per-cluster instance ranges, with an optional small compute pass writing indirect arguments, which is the limited GPU-driven form worth having if encoding stays the limit.
- **Meshlets and cluster LOD**: cutting big meshes into spatial clusters so cascades cull pieces took the first cascade from 2.35 to 1.76 M triangles but wasn't kept. No measured scene is limited by triangles a finer cull would remove. The heavy scenes are limited by alpha-tested foliage (which Nanite itself handles poorly: UE 5.7 added voxel fallbacks for it) and by the frame thread.
- **What changed**: wgpu 30 now has experimental mesh shaders on DX12, Vulkan and Metal. That removes "no backend has them" but not the other reasons, and Android-class GPUs and GLES still lack them (AXP portability).

**Verdict: not now.** Revisit when a measured scene's GPU time is mostly vertices of opaque, non-instanced high-poly meshes (a photogrammetry or kitbashed city scene, PI-8's city), and then prototype cluster culling plus `multi_draw_indexed_indirect` on DX12 and Vulkan first, with the CPU path kept for Metal and mobile.

## Global illumination

### DDGI

Axcenity's ray-traced probe GI is DDGI-style already: probes in camera-following cascades (spacings 3/12/48/192 studs) and in placed volumes; rays per probe on a rotated spherical Fibonacci spiral; hits lit by the sun, lamps and the probes themselves (multi-bounce); hysteresis; inside-wall flags; relighting on the GPU from cached hits so only a quarter of each batch is traced (RP2); and a software BVH tracer for GPUs without ray queries (RL3). It runs on every compute-capable GPU.

The piece of DDGI it lacks is **per-probe visibility**: depth moments in a small octahedral map per probe, and a Chebyshev test so a surface ignores probes it can't see. It's the main defence against light leaking through thin walls that inside-wall flags miss. Cost: about 0.5 KB a probe and a second lookup per probe per pixel. Earlier records put it "later, only if leaks show" ([global-illumination.md](global-illumination.md)); with rays already traced for each probe, the depths are nearly free to gather. **Recommended next**, as its own PR, after the forest-shade thread's GI work lands (it touches the same `ray_gi*` shaders), and judged on a leak case in Paul's interiors.

### RTXGI

NVIDIA's DDGI SDK (RTXGI-DDGI 1.x) and RTXGI 2.0 (SHaRC, NRC) are both under the **NVIDIA RTX SDKs License** (read from `License.txt` in NVIDIAGameWorks/RTXGI-DDGI and `License.md` in NVIDIA-RTX/RTXGI). Section 4(e): "You may not use the SDK in any manner that would cause it to become subject to an open source software license", which names licences that require source distribution or derivative works. Distribution is in object code only, with notices and terms at least as protective as NVIDIA's. That is incompatible with shipping it in an Apache-2.0 engine. **Excluded.** Axcenity's DDGI is its own code from the published algorithm, which is allowed.

### SDFGI and voxel GI

Both keep a second representation of the scene (signed distance fields in cascades, or a voxel grid) and update it as the world changes. Godot's SDFGI and VoxelGI are MIT, AMD's Brixelizer GI (FidelityFX SDK 1.1, sparse distance fields) is MIT, so licensing isn't the obstacle. Cost and fit are:

- They solve what probe GI with a software tracer already solves on GPUs without ray queries (RL3), and the roadmap rules out a second scene representation ([runtime-lighting-parity.md](runtime-lighting-parity.md)).
- Voxelizing Axcenity's worlds (wind-bent foliage, tens of thousands of instances) every change is the same frame-thread cost that PI-18 spent a week cutting from the ray scene.
- Brixelizer is HLSL with wave intrinsics for DX12 and Vulkan; a WGSL port is large and wave operations aren't on every backend.

**Verdict: no.** What would change it: sharper indirect light than probes give (a cave or a lit interior where probe spacing shows) on GPUs without ray queries, which per-pixel screen traces or probe visibility would address first.

## Licences checked

| Code | Licence | Compatible with Apache-2.0 | Source |
|---|---|---|---|
| wgpu, wgpu-hal, naga 30 | MIT OR Apache-2.0 | Yes (in use) | crates.io |
| ash 0.38 | MIT OR Apache-2.0 | Yes (already in `Cargo.lock` via wgpu-hal) | `LICENSE-MIT` in ash-rs/ash |
| meshoptimizer | MIT | Yes (in use, vendored by `meshopt` 0.7) | `LICENSE.md` in zeux/meshoptimizer |
| AMD FidelityFX SDK 1.1 (Brixelizer GI, denoisers) | MIT | Yes | `LICENSE.txt` at tag v1.1.4 |
| Godot (SDFGI, VoxelGI) | MIT | Yes | `LICENSE.txt` in godotengine/godot |
| NVIDIA RTXGI-DDGI 1.x, RTXGI 2.0, NRD | NVIDIA RTX SDKs License | **No** (§4(e)) | `License.txt`, `License.md` |
| DDGI paper (Majercik et al., JCGT 2019) | Algorithm | Yes (own implementation) | — |

## Measured

Filled in from the PRs' runs.

| Change | Scene | Off | On | Notes |
|---|---|---|---|---|
| BLAS compaction | Desert Homestead, RT all, card memory peak (MB) | 4,633 / 4,628 | 4,636 / 4,633 | 1,512 of 1,512 mesh BLASes compacted; process memory 3,609/3,608 → 3,614/3,611 MB; FPS 106.9/106.3 → 106.2/106.1; AS pass 0.45 ms both. No saving, see below |
| BLAS compaction, meshes and still groups | Desert Homestead, RT all, wgpu allocator (MB) | 2,616 allocated in 3,140 reserved | 2,415 allocated in 3,140 reserved | Mesh BLASes 156.5 → 63.8 (1,512); still group BLASes 178.1 → 70.3 (120, all compacted); 201 MB freed for later resources; reserved unchanged (14 blocks) |
| Vertex cache order | Repository models (cloud, ACMR) | 1.393 | 0.729 | 129,170 triangles |
| Vertex cache order | Desert Homestead, Ultra (FPS) | 131.0 / 131.7 | 132.0 / 132.9 | +0.9%; 1% low 113.0/113.3 → 113.6/114.3; GPU median 7.55/7.52 → 7.50/7.45 ms, all in the scene pass (4.15/4.14 → 4.10/4.08 ms); prepass, shadows and draw counts unchanged |
| Vertex cache order | Desert Homestead, RT all (FPS) | 106.6 / 106.5 | 106.9 / 106.9 | +0.3%; 1% low 93.1/93.3 → 94.5/94.0; scene pass 3.47 → 3.43 ms |

All on Paul's PC (RX 9070 XT, Fedora, Vulkan/RADV), 2560×1440, pinned, two runs each, 2026-12-01.

**Why compaction saved no memory.** Each figure is the peak over the measured frames, and every BLAS is built (uncompacted) before any is compacted, so the peak can't fall. Beyond that, wgpu sub-allocates resources from big blocks of driver memory (gpu-allocator) and gives a block back only once it is wholly free; an uncompacted BLAS freed in the middle of a block leaves space later resources reuse, but the card's memory use doesn't drop. `--bench` now prints what the allocator holds by name, allocated against reserved. A second run (one each way, unpinned) showed mesh BLASes at **156.5 MB built and 64.0 MB compacted (-59%)**, allocated memory 2,616 → 2,523 MB, and reserved unchanged at 3,140 MB in 14 blocks. The 120 still group BLASes (178.1 MB) were the biggest ray tracing allocation left and weren't compacted, so they now are too; a third run (pinned) showed them at 70.3 MB compacted (-61%), and ray tracing's acceleration structures at 134 MB instead of 335 MB in all. The saving is memory that later resources (streamed textures, meshes added while editing) reuse instead of taking more from the driver; it doesn't lower the load-time peak.

## Sources

- wgpu 30.0.2 source: `wgpu-types/src/features.rs`, `wgpu-hal/src/{dx12,vulkan,metal}/adapter.rs`, `wgpu-core/src/command/ray_tracing.rs`, `wgpu/src/api/{blas,queue}.rs`.
- [hardware-ray-tracing.md](hardware-ray-tracing.md), [global-illumination.md](global-illumination.md), [runtime-lighting-parity.md](runtime-lighting-parity.md), [aaa-rendering-techniques.md](aaa-rendering-techniques.md), [performance-initiative/techniques.md](performance-initiative/techniques.md), [engineering-audit/02-rendering.md](engineering-audit/02-rendering.md).
- NVIDIA RTX SDKs License: https://github.com/NVIDIAGameWorks/RTXGI-DDGI/blob/main/License.txt, https://github.com/NVIDIA-RTX/RTXGI/blob/main/License.md
- meshoptimizer: https://github.com/zeux/meshoptimizer (MIT)
- AMD FidelityFX SDK: https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK (MIT), Brixelizer GI: https://gpuopen.com/fidelityfx-brixelizer/
- Godot: https://github.com/godotengine/godot/blob/master/LICENSE.txt (MIT)
- ash: https://github.com/ash-rs/ash (MIT OR Apache-2.0)
- Majercik, Guertin, Nowrouzezahrai, McGuire, "Dynamic Diffuse Global Illumination with Ray-Traced Irradiance Fields", JCGT 8(2), 2019.
