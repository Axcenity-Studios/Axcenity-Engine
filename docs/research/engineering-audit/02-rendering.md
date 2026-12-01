# EA02: Rendering and graphics audit (2026-12-01, main 6044416)

Scope: `crates/render`, `crates/render-types`, the draw-list side of `crates/scene` (`draw_list.rs`, `retained.rs`, `still_groups.rs`), terrain rendering, the WGSL shaders, `docs/rendering*`, the rendering wiki pages, ADR-0009, ADR-0025, ADR-0051 and ADR-0052, and the research docs for ray tracing, GI, AAA techniques and foliage. Everything here comes from reading the code; nothing was built or run. Performance numbers are quoted from the repo's own measurement records, and the citation is given each time.

## Summary

The renderer is well built for a forward+ wgpu engine. It is measured more carefully than most engine renderers: CPU time per section, GPU time per pass, `--bench` reports, stress scenes and a desktop request queue. It has strict resource budgets (ADR-0051), LODs with hysteresis and cross-fades, shadow-caster culling by cascade, kept lamp shadows, parallel encoding, frame pacing (ADR-0052) and an optional ray-traced tier whose tests run on lavapipe.

Its strongest parts are its measurement habits and how it manages resources. Nearly every cache is bounded and freed by use. Every feature pays nothing while it is off.

The problems are structural, plus a few GPU gaps that existing plans name but haven't built:

1. **Frame orchestration has outgrown ADR-0009's premise.** `ScenePipeline::draw` is one function of about 2,200 lines, `ScenePipeline` has 152 fields, and resource rebinding depends on 19 hand-placed `bind_frame()` calls. A full render graph is still not justified, because wgpu already places barriers and cannot alias memory. A lighter fix is justified: a bindings key that is checked once per frame, and the frame split into phases.
2. **The ray-traced path has no temporal denoiser**, although the RT1 plan included one. In Overgrown Street, ray-traced shadows cost 9.8–34.7 ms. The far sun cascades are also still drawn from scratch whenever their turn comes, with no static cache (AAA rec 1). These are the two largest GPU costs the repo has measured and not yet addressed.
3. **Some hitches have no owner.** The swapchain image is acquired before about 15 ms of CPU work. Surface-shader pipelines are freed after 600 frames and recompiled in the frame they come back, even under ADR-0051's keep rule. First sights still stall for 30–62 ms. The material binding layout reuses texture slots under the default limit of 16 textures, and some combinations are lost, for example a skin's second colour map replaces its occlusion map.

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| Frame orchestration (pass order, bind invalidation) | 3 | `render/src/renderer/scene.rs:714-2922`, `:3123` | Works, but one 2,200-line function plus 19 manual `bind_frame()` sites (EA02-01) |
| Render graph | 7 (as a full RDG) | ADR-0009 | wgpu already places barriers and has no aliasing API; only maintainability would gain (EA02-02) |
| Frame pacing, one frame ahead | 1 | `render/src/pacing.rs`, `scene.rs:3417` | Measured and well reasoned. ADR-0052 is still "Proposed". Acquire happens early (EA02-03) |
| Draw list and retained items | 1 | `render/src/draw_list.rs`, `scene/src/retained.rs`, `still_groups.rs` | M4 plus PI-16 groups. Per-item culling and instance writes remain (PI-16) |
| Culling (frustum, casters, clusters) | 1 | `renderer/culling.rs`, `lighting.rs:633`, `clusters.rs` | GPU occlusion culling was built and dropped (Paul, 2026-11-28); respected |
| LOD, stand-ins, cull distances | 1 | `renderer/lod.rs` | Hysteresis, 30-frame dithered fades, far-cascade LODs, `_PROXY` stand-ins |
| HLOD | 2 | `lod.rs` (`STAND_IN_LEVEL`), `ray_groups.rs` | Trees only. Building HLOD waits for PI-8's city scene (PI-14 #8) |
| Instancing and batching | 1 | `lighting.rs:1479` (`plan_draws`), `encoders.rs` | 200k parts in 110 draws (PI-13). Whole instance buffer rewritten every frame (EA02-14) |
| GPU-driven rendering | 6 | n/a | Indirect draws only for grass (`grass.rs`). PI-14 #1 and #2 say not justified. A GPU-resident group form is proposed (EA02-14) |
| GPU resources, budgets, eviction | 1 | `undrawn.rs`, `texture_budget.rs`, `uploads.rs` | Bounded caches. Exceptions: surface-shader pipelines (EA02-04) and first-sight stalls (EA02-11) |
| Material system and PBR | 3 | `lighting.rs:2171` (`material_textures`), `shader.wgsl:880-905` | Six shading models in one uber-shader. Texture slots reused under the 16-texture limit (EA02-06, EA02-07) |
| Lights (tiled forward+) | 1 | `lighting.rs:320` (`plan_lights`) | 1,000 lamps at 0.74 ms of scene (baselines.md:199). The tile array is uploaded in full every frame (EA02-12) |
| Sun cascades | 2 | `scene.rs:2924` (`schedule_cascades`), `lighting.rs:890` | PCSS, turn-taking, far-cascade LOD and stand-ins. No static cache (EA02-08) |
| Lamp shadow cache | 1 | `renderer/lamp_shadows.rs` | Layers kept by fingerprint, moving casters drawn over them |
| Contact shadows, GTAO (RP1) | 1 | `ssao.wgsl`, `lighting.wgsl` | Fine |
| Hardware RT: AS build (RT0, PI-18) | 2 | `renderer/ray_tracing.rs`, `ray_still_cache.rs`, `ray_sway.rs` | TLAS rebuilt every frame because wgpu has no refit. PI-18 owns the CPU build cost |
| RT shadows (RT1, LE1, LE3) | 2 | `renderer/ray_shadows.rs`, `ray_shadows.wgsl` | Spatial blur only, with TAA expected to do the temporal part. No denoiser (EA02-09) |
| RT AO (RT3), RT reflections (RL4), SSR | 1 | `ray_ao.rs`, `ray_reflections.rs`, `screen_reflections.rs` | Costs are known (RT AO 6.0 ms in Overgrown, aaa-rendering-techniques.md:13) |
| Probe GI: RT2, RL3 software, R18, RP2 relight | 1 | `ray_gi.rs`, `ray_soft.rs`, `light_probes.rs`, `realtime_gi.rs` | Ray results kept and probes relit from them (RP2). Software BVH fallback |
| TAA and motion vectors | 1 | `renderer/temporal.rs`, `temporal.wgsl` | No preset picks TAA. The ray-traced look does (`render-types/src/graphics.rs:1205`) |
| Upscaling: FSR 1 EASU+RCAS, TAAU (G9), dynamic resolution (PI-4) | 2 | `post.rs`, `upscale.wgsl`, `temporal.rs` | No texture mip bias below 100% (EA02-10) |
| Post (bloom, tone map, grading, lens, auto exposure) | 1 | `post.rs`, `grading.rs`, `lens.rs`, `auto_exposure.rs` | Auto exposure reads back with non-blocking `map_async` |
| Terrain | 2 | `renderer/terrain.rs`, `scene/src/terrain.rs` | Geomipmapped chunks with watertight seams. One draw and bind group per chunk (PI-6: "Not now") |
| Grass (GPU placed, indirect) | 2 | `renderer/grass.rs`, `grass_place.wgsl` | G1 and G2 built. Painted density map not yet (foliage-grass-seasons.md:79) |
| Painted foliage, wind, foliage table | 1 | `foliage.rs`, `ray_sway.rs`, ADR-0053 | Clustered plants, bent BLAS bundles every other frame |
| Water | 1 | `renderer/water.rs`, `water.wgsl` | Scene copy only at Medium reflection quality and above. RT water reflections (LE5) |
| Volumetric fog, clouds, sun rays | 1 | `fog.rs`, `cloud_trace.rs`, `sun_rays.rs` | Clouds 0.14–0.30 ms after tracing moved before the scene pass (performance.md:537) |
| GPU particles | 1 | `gpu_particles.rs` | 1M particles at 4.4 ms GPU (README.md:93) |
| GPU timing and profiling | 2 | `renderer/gpu_timer.rs`, `cpu_timer.rs` | Pass labels don't match their contents (EA02-05) |
| Backends (DX12, Vulkan, Metal via wgpu 30) | 1 | `adapters.rs`, `pipeline_cache.rs` | DX12 default on Windows (measured). Pipeline cache on Vulkan only |
| HDR display output | 6 | n/a | Not on the roadmap. See "Deliberately not recommended" |

## Findings

### EA02-01: Frame orchestration: one 2,200-line `draw`, a 152-field `ScenePipeline`, and 19 manual rebind sites
- **Status:** 3
- **Evidence:**
  - `ScenePipeline::draw` runs from `crates/render/src/renderer/scene.rs:714` to `:2922`.
  - The struct is at `crates/render/src/renderer/types.rs:1176-1503`: 152 fields, 15 of them `Option<Box<…>>` feature passes.
  - `bind_frame()` (`scene.rs:3123-3265`) rebuilds 6+ bind groups: the frame, prepass, water, fog, ray GI, ray reflections, camera-probe faces and shadow groups. It is called by hand from 19 sites inside `draw` and `apply_graphics`: `scene.rs:453, 586, 708, 735, 773, 787, 802, 831, 853, 957, 1028, 1066, 1083, 1157, 1166, 1187, 1201, 1231, 1831`, plus `debug_views.rs:163`. Each site is a place where code reallocates something that `bind_frame` reads, for example the weather field buffer growing (`scene.rs:1221-1232`) or the posing arena regrowing (`scene.rs:1526`, then `:1830`).
  - The Add-a-Render-Feature recipe never mentions this rule (`wiki/Guides/Recipes/Add-a-Render-Feature.md:25`).
- **Impact:** A new pass that reallocates a frame-bound resource and forgets the call binds a stale or freed resource. Nothing catches this. Several flips in one frame rebuild the bind groups several times. Reviewing a change to the frame needs the whole 2,200-line function in your head. ADR-0009's argument was "one readable function" (`docs/rendering/temporal.md:63`), and that is no longer true.
- **Recommendation:** Don't build a render graph (see EA02-02). Do two smaller things.
  1. Give every resource that `bind_frame` reads a generation counter, and compute a `FrameBindingsKey` from them. Call `refresh_frame_bindings()` once, before encoding, and rebuild only when the key changed. Delete the 19 call sites.
  2. Split `draw` into ordered phase methods with an explicit `FramePlan` value between them: `plan` (setup, LOD, uses, uploads, culling, casters), `prepare_effects` (uniforms and the RT, fog and reflection plans), `encode_views` (posing, AS, shadows, prepass, rays), `encode_scene`, `encode_post_ui`.
- **Acceptance criteria:**
  - No function under `renderer/` is longer than 400 lines.
  - Frame bind groups are rebuilt at most once per frame. Add a counter to `RenderStats`, and a test that toggles decals, SSR, ray shadows and water copy in the same frame and expects 1.
  - Every `render` image test and the `graphics` references stay pixel-identical.
  - Container CPU sections (`bench_project_frame_thread`) stay within ±3%.
- **Priority:** P2
- **Size:** M
- **Extends:** ADR-0009 / L8 (the maintainability revisit), organize skill
- **Compares:** Unreal RDG and Unity's URP RenderGraph get this invalidation from declared pass inputs. Godot's RenderingDevice uses uniform-set caches that are invalidated when a resource is freed. Axcenity needs the invalidation, not the scheduler.

### EA02-02: Is a render graph justified now? Not as a full RDG. ADR-0009's revisit trigger has fired and should be recorded.
- **Status:** 7 (for a full graph with aliasing)
- **Evidence:**
  - There are 16 timed pass groups (`gpu_timer.rs:32-71`) and about 40 `begin_render_pass` or `begin_compute_pass` call sites across 25 files. Some run in loops: shadow views, bloom levels, camera-probe faces.
  - About 15 feature passes are optional, and their targets exist only while used (`FrameTargets`, `types.rs:1073-1117`).
  - wgpu tracks resource states and inserts barriers itself, and its safe API cannot alias transient memory. So the two big wins of Unreal RDG and Unity RenderGraph, automatic barriers and aliasing, are not available here or not needed.
  - PI-14 #13 found no measurement where frame targets crowd the memory budgets (`docs/research/performance-initiative/techniques.md:23`).
  - No ordering bug appears in the QA findings (`docs/research/qa-audit/findings.md`).
  - ADR-0009's revisit condition was "once wgpu is upgraded (M12) and the GPU-driven path (L5) is on the table" (`ADR-0009…:35`). M12 is done (wgpu 30, `Cargo.toml:292`). L5 was dropped (techniques.md #2). The ADR says neither.
- **Impact:** None at runtime. The real cost is the maintainability problem in EA02-01.
- **Recommendation:**
  - Amend ADR-0009 with a dated re-evaluation that records this evidence: wgpu barriers, no aliasing API, the pass count, no memory pressure.
  - Replace its trigger with measurable ones: frame targets above 15% of the texture budget in `RenderStats`, or a second bug from a stale binding or wrong pass order.
  - Do EA02-01 instead of a graph.
- **Acceptance criteria:** The ADR is amended with the counts above and the new triggers. The wiki ADR index shows "Accepted (re-evaluated 2026-12)".
- **Priority:** P3
- **Size:** S
- **Extends:** ADR-0009 / L8
- **Compares:** In UE5 and URP 6 a render graph is required because they target consoles and Vulkan/DX12 directly, where aliasing and barriers are hand-managed. wgpu takes away the barrier half of that case.

### EA02-03: The swapchain image is acquired before the CPU's frame work
- **Status:** 3
- **Evidence:**
  - `Renderer::render` calls `surface.get_current_texture()` (`crates/render/src/renderer.rs:886-888`) before `self.scene.draw(...)` (`:915-916`).
  - All of planning, culling, uploads, ray-scene preparation and encoding happens inside `draw`.
  - The acquired `view` is first used by `post.draw` and the UI pass (`scene.rs:2712-2717`, `:2779-2786`).
  - ADR-0052 measured `get_current_texture` waiting 3 ms a frame when the GPU is the slower side. The player's present wait is the rest of the frame after a 4.8 ms Render step (`docs/rendering/performance.md:435`).
- **Impact:** The CPU blocks on the acquire before doing about 5–20 ms of work that doesn't need the image. With vsync this adds the wait to latency and serialises CPU work behind presentation. Vulkan and DX12 guidance is to acquire as late as possible.
- **Recommendation:**
  - Split the frame. Everything that targets offscreen targets is recorded first. Then acquire, then record the composite, debug view and UI into the acquired view, then submit.
  - `FrameEncoders` already records parts, so only the last part needs the view.
  - `TextureRenderer` is unaffected.
- **Acceptance criteria:**
  - In the player, `present_wait`'s acquire share falls to below 0.5 ms median whenever `Render` is above 5 ms.
  - The `AXCENITY_BENCH_LATENCY` median is no worse at 1996×998 and 2560×1405 (ADR-0052's two cases).
  - Frame rate in Desert Homestead's paced run is at least the current one (a desktop request through the benchmark thread).
  - The frame-pacing tests (`renderer/tests/frames_ahead.rs`) pass.
- **Priority:** P2
- **Size:** M
- **Extends:** ADR-0052 (frame pacing, its "just in time" refinement)
- **Compares:** Unreal (RHI) and Unity (Gfx thread) both acquire the back buffer at the last moment, inside the final present pass.

### EA02-04: Surface-shader pipelines are freed after 600 frames, even in a renderer that keeps what's undrawn
- **Status:** 3
- **Evidence:**
  - `SurfaceShaders::forget` keeps a pipeline only while `frame - last_drawn < KEEP_UNDRAWN_FRAMES` (600) (`crates/render/src/renderer/surface_shaders.rs:268-275`).
  - It is called unconditionally from `forget_undrawn` (`undrawn.rs:163`). That is unlike meshes and textures, which follow `keep_undrawn` and the 10-second clock (`undrawn.rs:136-145`).
  - A returning shader recompiles its six pipelines synchronously (`surface_shaders.rs:395-404`).
  - Scene pipelines cost about 0.9 s per launch on DirectX 12 for ten pipelines (`docs/rendering/pipeline.md:10`), and wgpu's pipeline cache exists only on Vulkan (PI-3).
  - 600 frames is 2.5 s at 240 fps.
- **Impact:** A material with a custom surface shader that leaves the view for a few seconds causes a compile hitch when it comes back, most of all on Windows. This is the same class of stall that ADR-0051 fixed for meshes and textures.
- **Recommendation:**
  - Pipelines are small. While `keep_undrawn` is on, keep them up to a count, for example 256 surface shaders, and evict the least recently drawn first.
  - Otherwise use `lately()` (seconds as well as frames), as meshes do.
  - Count compiles in `RenderStats`.
- **Acceptance criteria:**
  - New test: with `set_keep_undrawn(true)`, a surface-shader item left undrawn for 1,000 frames is drawn again with 0 new compiles.
  - Without keep-undrawn, nothing is freed before 10 seconds.
  - `the docs/rendering/models.md:25` sentence is updated.
- **Priority:** P2
- **Size:** S
- **Extends:** ADR-0051, PI-7 (the host's screen spikes)
- **Compares:** Unity and Unreal keep PSOs for the session and use PSO caches. Neither evicts by frame count.

### EA02-05: GPU pass timings are attributed to the wrong labels
- **Status:** 2
- **Evidence:**
  - `FramePass::PostProcessing` is labelled "Bloom, tone mapping and FXAA" (`gpu_timer.rs:67`). Its mark (`scene.rs:2679`) actually comes before TAA, motion blur, depth of field, TAA upscaling and auto exposure (`:2684-2711`).
  - `Scene` ("sky, items, terrain and sprites", `gpu_timer.rs:65`) also contains decals (`scene.rs:2590`), the water scene copy (`:2613`), the volumetric fog composite (`:2648`) and sun rays (`:2668`).
  - `Prepass` contains the motion-vector pass (`scene.rs:2304`).
  - RT AO is inside `AmbientOcclusion` (docs/rendering/ray-tracing.md:86).
- **Impact:** Profiler reports, PI-2 reports and the Performance Advisor show TAA and DoF cost as "Post-processing", and sun rays and fog as "Scene". The benchmark thread's per-pass comparisons with Unreal can't separate them.
- **Recommendation:**
  - Add `FramePass::Temporal` (motion vectors, TAA, motion blur), `Lens` (DoF), `SceneEffects` (fog composite, sun rays) and `RayTracedAo`.
  - Fix the labels and docs to match.
  - Bump `FramePass::COUNT` and update `stats_time_each_pass_the_frame_draws`.
- **Acceptance criteria:**
  - Each label lists only what is between its marks, checked by a test that enumerates the marks' order.
  - The sum of pass times is within 2% of the timed frame.
  - The report format's version is bumped (PI-2b).
- **Priority:** P2
- **Size:** S
- **Extends:** PI-2 / PI-2b, benchmark thread
- **Compares:** Unreal's `stat gpu` and Unity's Frame Debugger name TAA/TSR, DoF and fog separately.

### EA02-06: The material binding layout reuses texture slots under wgpu's default limit of 16 sampled textures
- **Status:** 3
- **Evidence:** `material_textures` (`crates/render/src/renderer/lighting.rs:2171-2236`) gives each shading model different meanings for the same eight slots:
  - Skin's masks sit in the metalness, emissive and opacity places.
  - Hair's atlas sits in metalness and its flow map in specular.
  - A toon ramp and skin's defined normal sit in specular.
  - A skin's second colour map sits in the occlusion place (`:2221`), so it **replaces** a skin's occlusion map (`:2236-2240`).
  - Values travel "in the surface shader's place" (`:2452`, `:2460`).
  - The CLAUDE.md rule is that a new frame texture "must share or replace a binding" (`crates/render/CLAUDE.md`).
  - Devices are opened with default limits. Only the RT and pipeline-cache paths change them (`adapters.rs:155`). The adapter's real limit is already recorded in the GPU report (`render/src/hardware.rs:53`).
- **Impact:** Feature combinations are silently lost, such as skin age blend plus an occlusion map. Every new shading model needs slot archaeology. Shader and CPU must agree on slot meanings that change per model, and only image tests check that.
- **Recommendation:**
  1. Check the GPU reports from PI-2b for `max_sampled_textures_per_shader_stage` on the supported cards: Paul's RX 9070 XT on DX12 and Vulkan, any NVIDIA or Intel report, lavapipe, Apple Metal.
  2. If every supported desktop adapter allows at least 24, request 24 and give each model its own named slots, keeping a 16-slot fallback only if a supported adapter needs it.
  3. If not, move per-model extras into a small per-material texture array.
  - Bindless stays rejected on performance grounds (PI-14 #4). This finding is about correctness and maintainability.
- **Acceptance criteria:**
  - A skin material with a second colour map and an occlusion map shows both (new image test).
  - No "in X's place" multiplexing is left in `material_textures`.
  - The `graphics` references are unchanged.
  - Startup still succeeds on lavapipe.
- **Priority:** P2
- **Size:** L
- **Extends:** PI-14 #4 (bindless) follow-up, ADR-0036 (character shading models)
- **Compares:** Unity HDRP's Lit shader declares about 20 texture properties per material. Unreal's material compiler allocates samplers per material, and shared samplers lift the 16-sampler limit.

### EA02-07: One uber-shader serves six shading models through uniform branches, and its register cost has never been measured
- **Status:** 4
- **Evidence:**
  - `SCENE_SHADER` concatenates sky, fog, clouds, lighting, sway, shader, skin, hair, cloth and surface WGSL (`crates/render/src/renderer/gpu.rs:27-39`): about 6,600 lines.
  - `fs_main` picks unlit, toon, skin, hair, cloth or thin-cloth through runtime `if` on `maps.shading.x` (`shader.wgsl:888-905`).
  - Nothing in the repo uses WGSL `override` constants (none in `shader.wgsl`).
  - No VGPR or occupancy figure appears anywhere in `docs/rendering` or the performance initiative.
  - The scene pass in Overgrown Street is 3.0 ms of plant pixels alone (aaa-rendering-techniques.md:11).
- **Impact:** The GPU compiler allocates registers for the worst branch: skin with its pre-integrated tables, or hair. That can lower occupancy for every standard-shaded pixel. This is unmeasured, so it is a hypothesis, not a known loss.
- **Recommendation:**
  1. Measure first. Read the fragment shader's VGPR count and occupancy from a radv pipeline dump or a Radeon GPU Profiler capture on the desktop, for the standard path.
  2. If it is above the count a standard-only build gets, specialise `fs_main` per shading model with pipeline-overridable constants. Pipelines are already sorted by `pipeline_rank` (`lighting.rs:2100`), so the extra pipeline switches cost little.
- **Acceptance criteria:**
  - A desktop request reports VGPRs for the standard and the specialised `fs_main`.
  - Adopt only if Desert Homestead's and Overgrown Street's Scene pass get at least 5% faster with pixel-identical stills.
  - PI-3 cold-start pipeline time grows by at most 20%.
- **Priority:** P2
- **Size:** M
- **Extends:** NEW (GPU measurement through the benchmark thread)
- **Compares:** Unreal and Unity compile per-material, per-shading-model permutations. Godot uses specialisation constants and ubershader fallbacks only while compiling.

### EA02-08: Far sun cascades are drawn from scratch on their turn; static casters are not cached
- **Status:** 5
- **Evidence:**
  - The far cascades take turns (`scene.rs:4208-4235`; `FARTHEST_CASCADE_TURN = 4`, `HEAVY_SHADOW_CASTERS = 12000`).
  - Only lamp layers are kept between frames (`lamp_shadows.rs:127`). The sun's cascades are always drawn with `LampDraw::All`, whole (`scene.rs:2072-2081`), unlike spot and point layers (`:2083-2104`).
  - The AAA research's top-ranked item, "Cache the far cascades (static cache plus scrolling)", is marked not done (`docs/research/aaa-rendering-techniques.md:15`, `:346`).
  - Measured cost: cascade 4 was 5.1 ms on average and 10.4 ms on frames that draw it (`aaa-rendering-techniques.md:11`). After turn-taking and far LODs it is 1.1–2.2 ms a frame on average with spikes (`docs/rendering/shadows.md`, Far shadow detail).
- **Impact:** The largest raster GPU cost left in foliage-heavy scenes. The turn-taking that keeps the average down leaves spikes that show in the 1% lows.
- **Recommendation:**
  - Give the sun's two far cascades the lamp-shadow treatment. Keep a static-caster depth layer per cascade, keyed by the sun direction (re-render past a threshold angle), the cascade's texel-snapped origin, and the static casters' fingerprint, as `lamp_shadows::fingerprint` already does.
  - Each frame, copy the cached layer and draw only moving and swaying casters over it.
  - Scroll the cascade with the camera by re-rendering only the newly exposed strips, or, as a first step, re-render it whole only when its snapped origin moves.
- **Acceptance criteria:**
  - Overgrown Street, owner-ultra, 2560×1405, still camera and still sun: the two far cascades average at most 0.5 ms together, and the 1% low is no worse than with turn-taking.
  - Walking path: no more than today.
  - Stills differ from the uncached build by at most 8/255 in 0.1% of pixels.
  - A test checks that moving the sun 1° or editing a static caster redraws the layer.
  - GPU timing comes from a benchmark-thread request.
- **Priority:** P1
- **Size:** L
- **Extends:** aaa-rendering-techniques.md rec 1 (and rec 2 for opaque far proxies), lamp_shadows.rs
- **Compares:** HDRP cached and mixed shadow maps, Unreal Virtual Shadow Maps (page caching of static geometry), Far Cry's scrolling cascades (Acton 2012).

### EA02-09: Ray-traced shadows have no temporal denoiser, although RT1's plan had one
- **Status:** 2
- **Evidence:**
  - The plan: "port the FidelityFX shadow denoiser to WGSL in RT1" (`docs/research/hardware-ray-tracing.md:130`).
  - What was built: spatial `cs_blur_across` and `cs_blur_down`, plus TAA expected to average rays that turn each frame (`docs/rendering/ray-tracing.md:70`). "Near-field-only RT shadows, checkerboarding and a shadow denoiser are not done" (`aaa-rendering-techniques.md:16`).
  - Costs: 9.8–34.7 ms in Overgrown Street even after one query per ray (ray-tracing.md:76). Half resolution saved 13–41% of frame rate (ray-tracing.md:68).
  - No denoiser appears in `ray_shadows.rs` or `NOTICE`.
  - Without TAA, which no preset picks (`render-types/src/graphics.rs:1032-1033`), the per-frame turn is off, so soft RT shadows keep a fixed pattern.
- **Impact:** RT shadows are the largest optional GPU cost. Quality per ray is low, so High needs 4 rays a pixel. PI-18's target of keeping RT within GI Off + 1.5 ms can't be reached through the AS build alone.
- **Recommendation:**
  - Port the FidelityFX Shadow Denoiser (MIT): tile classification, temporal reprojection with the existing motion vectors, 1 ray per pixel at Half.
  - Optionally add the near-field reach the AAA doc suggests (40–60 units, cached cascades beyond, which pairs with EA02-08).
  - Keep the current smoothing as the fallback.
- **Acceptance criteria:**
  - Overgrown Street, 2560×1405: RT shadows on the canopy view at no more than 50% of today's Medium cost.
  - Mean absolute error against a 16-ray reference no worse than today's Medium.
  - Frame-to-frame difference of a still camera under MSAA (no TAA) below today's TAA result.
  - Lavapipe image tests updated.
  - The `NOTICE` entry is added.
- **Priority:** P1
- **Size:** L
- **Extends:** RT1 / RT5, aaa-rendering-techniques recs 3 and 4, PI-18 (shared budget)
- **Compares:** Unreal's ray-traced shadows and MegaLights denoise every effect. HDRP RT shadows use a temporal plus spatial denoiser at 1 sample per pixel.

### EA02-10: TAA upscaling samples textures without a mip bias
- **Status:** 2
- **Evidence:**
  - "Textures aren't sampled with a mip bias at lower scales, so fine textures look as soft as the scene's size" (`docs/rendering/temporal.md:48`; also `wiki/Engine-Systems/Rendering.md:143`).
  - No `textureSampleBias` or bias uniform appears in any `.wgsl` file (grep).
  - wgpu's `SamplerDescriptor` has no LOD bias field, so the bias has to be in the shader.
- **Impact:** Dynamic resolution (PI-4: an average scale of 0.90 at 4K) and every render scale below 100% lose texture detail that TAAU could recover.
- **Recommendation:**
  - Add `Frame::noise.z = log2(render width / output width)`. Use it only while TAA upscales.
  - Sample material maps with `textureSampleBias` in `shader.wgsl` and `terrain.wgsl`. Leave UI and post alone.
- **Acceptance criteria:**
  - In `renderer/tests/upscaling.rs`, a fine-checker texture at 50% scale under TAAU comes at least 30% closer to native (mean absolute difference) than today.
  - The existing ghosting and shimmer tests (`upscaling_taa_leaves_no_ghost_behind_a_moving_part`) still pass.
  - At 100% scale, pixel-identical.
- **Priority:** P2
- **Size:** S
- **Extends:** G9 (stage 2), PI-4
- **Compares:** FSR 2/3, DLSS and Unreal TSR all require a negative mip bias of log2(render/output).

### EA02-11: First sights still stall for 30–62 ms; progressive texture residency is not among ADR-0051's options
- **Status:** 2
- **Evidence:**
  - "First sights are as they were (30–62 ms), by choice" (`docs/rendering/performance.md:539`, `:558`).
  - ADR-0051 compared only full synchronous upload against a background upload that shows a white texture or a missing mesh.
  - Background uploads show white until done (`renderer/uploads.rs:8-9`). Uncooked textures get mips made on the CPU (`gpu.rs:1474`, `mip_levels`).
  - What a first-sight frame spends its time on was never profiled (performance.md:556, "wasn't profiled").
- **Impact:** Every camera cut, teleport or new area in the player hitches by 2–4 frames' worth. PI-7 lists the host's screen spikes as high priority (README.md:36).
- **Recommendation:**
  1. Profile one first-sight frame (eu-stack, `AXCENITY_BENCH_TIMELINE`).
  2. If texture upload or mip generation dominates, upload a texture's mip tail (levels at 128 px and below) in the frame and queue the rest to the existing upload thread. The texture then shows a blurred version for a few frames instead of white or a stall. Meshes stay synchronous.
  3. This changes ADR-0051's trade-off, so Paul has to choose.
- **Acceptance criteria:**
  - Desert Homestead's tour: every first-sight cut is at most 20 ms on the desktop.
  - Captured frames after a cut show no white or missing item. A lower mip for at most 10 frames is allowed.
  - Memory stays within the budgets.
- **Priority:** P2
- **Size:** M
- **Extends:** PI-7 (host screen), ADR-0051
- **Compares:** Unreal's texture streaming and Unity's mipmap streaming show lower mips first, never white.

### EA02-12: The light tile array is allocated and uploaded in full every frame
- **Status:** 3
- **Evidence:**
  - `plan_lights` allocates `vec![0; tiles × 65]` u32 each frame (`crates/render/src/renderer/lighting.rs:366`). `scene.rs:1284-1295` uploads it whole whenever there is any light.
  - At 32-px tiles that is 3,520 tiles × 65 × 4 B ≈ 0.9 MB at 2560×1405, and 2.1 MB at 3840×2160, almost all zeros in a scene with a few lights.
  - The tile buffer is fixed at 9,216 × 65 × 4 ≈ 2.4 MB per renderer (`scene.rs:32-37`), including the editor's thumbnail and probe renderers.
- **Impact:** Small but steady: a large CPU fill and staging copy every frame, plus PCIe traffic. The 1,000-lamp scene measured 0.32 ms of "Lights and sky" in the container (baselines.md:179).
- **Recommendation:** Use compact lists: a per-tile (offset, count) header plus one packed index list, sized to what is actually used. Keep the vector between frames. `lighting.wgsl` changes only its tile lookup. Clustered lighting stays gated on PI-8 (PI-14 #5).
- **Acceptance criteria:**
  - With 50 lights at 2560×1405, tile bytes uploaded are at most 64 KB a frame.
  - The `lights high` stress scene's "Lights and sky" section is no slower.
  - Pixel-identical image tests.
- **Priority:** P3
- **Size:** S
- **Extends:** matrix.md "Tiled (Forward+) lights" row, PI-8 (lights scene)
- **Compares:** Unity's Forward+ and Unreal's light grid build lists on the GPU in compact form.

### EA02-13: GPU objects are created every frame in steady state
- **Status:** 3
- **Evidence:**
  - Sun rays: `create_buffer_init` and `create_bind_group` on every draw (`crates/render/src/renderer/sun_rays.rs:207-225`).
  - Ray-traced shadows create two or three bind groups a frame (`ray_shadows.rs:397`, `:465`, `:534`). RT AO and Ray Hits do too (`ray_ao.rs:137`, `ray_tracing.rs:1896`).
  - The turned-text sheet view is created per frame (`scene.rs:2749`).
- **Impact:** Allocator and driver churn every frame, and a per-frame GPU buffer allocation for a 1-uniform pass. Each is small, but it adds to the frame thread, which is the cap in Overgrown Street (15.7–21.2 ms, aaa-rendering-techniques.md:19).
- **Recommendation:** Keep these buffers and bind groups on the pass objects. Rebuild them only when their inputs (TLAS object, mask buffer, targets) change, using the same generation key as EA02-01.
- **Acceptance criteria:** In a steady frame with every effect on, `draw` creates 0 buffers and 0 bind groups. Test this with a counting wrapper, or by checking the pass objects' generations.
- **Priority:** P3
- **Size:** S
- **Extends:** frame-thread thread (PI-16 follow-up), EA02-01

### EA02-14: GPU-resident group instances, the remaining part of PI-16
- **Status:** 2
- **Evidence:**
  - Every frame `write_pieces` rewrites the entire instance buffer, including each shadow view's copies of its casters (`scene.rs:1585-1625`).
  - The buffer grows by powers of two and never shrinks (`scene.rs:4179-4185`).
  - PI-16's own record: "What's left per item is the renderer's Culling and batches (13 to 15 ms here) and Instances written (4.5 ms): each grouped item is still culled and written one by one" (performance.md, "Still parts in shared groups").
  - Keeping instances in the group and copying them on the CPU was 5% slower (performance.md:993).
  - InstanceRaw is 176 bytes (PI-10).
- **Impact:** Still worlds and painted foliage pay per-item CPU every frame that the groups were meant to remove. Overgrown Street's frame thread is the cap without RT.
- **Recommendation:**
  - Give each `Cluster` a persistent range of a GPU instance buffer, written once when the group forms or changes. That removes the CPU copy that made the earlier attempt slower.
  - Cull at group level on the CPU and draw a visible group's (first, count) ranges per batch.
  - Optionally add a small compute pass for per-item frustum and LOD inside visible groups, writing indirect args. This is the limited GPU-driven form that PI-14 #1 says to reconsider if encoding is still the limit.
  - Shadow views reuse the same ranges with their own group-level culls.
- **Acceptance criteria:**
  - `stress parts high` in the container: Instances written at most 0.5 ms, Culling and batches at most 3 ms.
  - Desktop R-request: GPU frame within +5% (from coarser culling), frame thread at least 30% shorter in Overgrown Street.
  - The randomized grouped-versus-ungrouped tests (`scene/src/retained_tests.rs`, `tests/grouped_items.rs`) draw the same pixels.
- **Priority:** P1
- **Size:** L
- **Extends:** PI-16 (its remainder), PI-14 #1 trigger
- **Compares:** Unity 6's GPU Resident Drawer (persistent instance data plus GPU culling) and Unreal's GPUScene. The point is to compare the data model, not to copy Nanite.

### EA02-15: Oversized, mixed-concern source files in `renderer/`
- **Status:** 3
- **Evidence:**
  - `renderer/scene.rs` has 4,762 lines (orchestration, bind groups, stats, uploads, UI text, pipeline creation).
  - `renderer/lighting.rs` has 2,846 lines. It mixes camera matrices (`:44`), the frame uniform (`:105`), light planning (`:320`), shadow casters and cascades (`:600-977`), material keys and uses (`:998-1336`, `:2438-2580`), draw planning and sort keys (`:1434-2170`), material textures and shading uniforms (`:2171-2437`) and instance packing (`:2584`). Most of it has nothing to do with lighting.
  - `render/src/draw_list.rs` has 3,007 lines of public data types, from UI to particles to weather.
- **Impact:** Slow review and code navigation. Merge conflicts between the performance and realism threads that touch the same files: PI-6 is blocked on RP4's terrain branch for exactly this reason (README.md:99).
- **Recommendation:** Split by concern without changing behaviour, using the organize skill:
  - `lighting.rs` into `lights.rs`, `shadow_views.rs`, `materials.rs` (keys, uses, textures, uniforms), `planning.rs` (plan_draws, sort keys) and `instances.rs`.
  - `draw_list.rs` into `draw_list/{ui,particles,atmosphere,items}.rs`, re-exported.
  - `scene.rs` into stats, uploads and UI text, plus EA02-01's phases.
- **Acceptance criteria:**
  - No non-test file under `crates/render/src` is over 1,500 lines.
  - The public API is unchanged (`cargo doc` item list diff empty).
  - All image tests are pixel-identical.
- **Priority:** P2
- **Size:** M
- **Extends:** organize skill, EA02-01

### EA02-16: The ray-traced tier relies on TAA, but no preset turns TAA on
- **Status:** 2
- **Evidence:**
  - Presets pick MSAA 4× at High and Ultra and FXAA at Medium (`crates/render-types/src/graphics.rs:1032-1033`). Only "Use the ray traced look" switches to TAA (`:1205-1214`).
  - RT shadows at Half resolution fill alternating diagonals only under TAA. Lamp shadows aren't smoothed and rely on TAA. Shading noise turns only under TAA (`docs/rendering/ray-tracing.md:68`, `:73`; `docs/rendering/shadows.md`, per-pixel noise).
  - A player who turns on a single RT effect through `UserGameSettings` keeps MSAA and gets fixed speckle.
- **Impact:** Inconsistent quality depending on how RT was turned on.
- **Recommendation:**
  - The cheap fix: `effective` adds a note, and the settings UI suggests TAA, whenever an RT effect is on without it.
  - The real fix is EA02-09, a temporal denoiser that doesn't depend on TAA.
  - TAA or TAAU as Ultra's default stays Paul's call (aaa rec 8).
- **Acceptance criteria:** `effective` notes "Ray traced shadows look best with TAA" whenever an RT effect is on and AA isn't TAA (unit test). EA02-09's MSAA stability criterion passes.
- **Priority:** P3
- **Size:** S
- **Extends:** RL2 / ADR-0013, aaa-rendering-techniques rec 8

## Outdated docs

| Doc | What it says | What the code does |
|---|---|---|
| `docs/rendering/pipeline.md:12` | "GPU time needs TIMESTAMP_QUERY, which only the editor and the benchmarks ask for … the player never does, so it never times anything" | The player's `Renderer::new` asks for `TIMESTAMP_QUERY` and `TIMESTAMP_QUERY_INSIDE_PASSES` (`crates/render/src/renderer.rs:501-504`), and PI-4 dynamic resolution steers from GPU timestamps |
| `docs/rendering/pipeline.md:16` | Known issue: the background clear through an sRGB view isn't encoded on AMD; "Fix when the sky becomes a drawn pass (stage 4)" | The sky has been a drawn pass for a long time (`sky_pipeline`, `scene.rs:2584`). The HDR target is cleared to black (`scene.rs:4289`) and the swapchain is written by the composite pass |
| `docs/rendering/temporal.md:63` | "the frame stays one readable function with a fixed order" | `draw` is about 2,200 lines (`scene.rs:714-2922`). See EA02-01 |
| `wiki/Architecture/Architecture-Decisions/ADR-0009-No-Render-Graph-Yet.md:35` | Revisit once M12 is done and L5 is on the table | M12 is done (wgpu 30, `Cargo.toml:292`). L5 was built and dropped (techniques.md #2). There has been no re-evaluation (EA02-02) |
| `wiki/Engine-Systems/Rendering.md:144` | "no GPU-driven culling (L5, now unblocked by M12)" | Paul dropped it on 2026-11-28 (techniques.md #2–3). "Unblocked" reads as if it were pending |
| `wiki/Guides/Recipes/Add-a-Render-Feature.md:25` (verified 2026-11-11) | The steps for adding a pass | They omit calling `bind_frame()` when a frame-bound resource is reallocated, which is the main pitfall (EA02-01) |
| `docs/research/competitive-development-roadmap.md:69` | G9 "stage 2 (temporal, inside TAA) not started" | The same document's `:498` and `:1104` say it shipped (#277). `renderer/temporal.rs` upscales |
| `docs/research/engine-modernization-report.md:70` | Rendering is "wgpu 25", sequenced at `renderer/scene.rs:532`, "RGBA8 textures only" | wgpu 30. `draw` is at `scene.rs:714`. BC7 cooked textures (`renderer.rs:496-503`). Mark the report as a dated snapshot |
| `crates/render/src/renderer/gpu_timer.rs:65-67` | `Scene` = sky, items, terrain, sprites; `PostProcessing` = bloom, tone mapping, FXAA | Each also contains several other passes (EA02-05) |
| `wiki/Architecture/Architecture-Decisions/ADR-0052-…md:5` | `adr_status: Proposed` | Its code ships in every host (`pacing.rs`, `player/src/window.rs`, `vendor/egui-wgpu`). Paul should accept it or record why it stays open |
| `crates/render/CLAUDE.md` (undrawn.rs line) | `undrawn.rs` frees what stops being drawn "after ten seconds" | Surface-shader pipelines and terrain layer arrays are freed by frame count alone (`surface_shaders.rs:268-275`, `terrain.rs:413-421`, 600 frames). See EA02-04 |

## Deliberately not recommended

- **A full render graph with transient aliasing (Unreal RDG and Unity RenderGraph style).** wgpu already places barriers, its safe API cannot alias memory, and no measurement shows frame targets pressing on the budgets (PI-14 #13). EA02-01 and EA02-02 get the maintainability benefit for far less.
- **GPU occlusion culling or HZB.** Built and dropped by Paul on 2026-11-28 after measuring about zero gain (techniques.md #2–3). The occlusion probe caps the gain at 5–10%. EA02-14 is about CPU instance cost, not occlusion.
- **Clustered (3D) lighting.** 1,000 lamps cost 0.74 ms of scene on the desktop (baselines.md:199). This stays gated on PI-8 as PI-14 #5 says. EA02-12 changes only how the lists are uploaded.
- **Meshlets, Nanite-style virtual geometry, mesh shaders.** wgpu has no mesh shaders on every backend, and no measured scene is triangle-bound (PI-14 #12).
- **Async compute and VRS.** wgpu 30 doesn't offer them on every backend (PI-14 #10–11).
- **A Lumen-style surface cache, voxel GI or SDFGI.** RT2 plus RL3 (software BVH) already covers dynamic GI on every compute-capable GPU, and the roadmap rules these out (runtime-lighting-parity.md).
- **NRD, DLSS or FSR ray reconstruction.** The licences or vendor SDKs don't fit, and there is no WGSL path (hardware-ray-tracing.md:126-130). EA02-09 uses FidelityFX (MIT).
- **Terrain chunks merged into one draw (PI-6).** PI-6 recorded "Not now" with a cost bound of about 0.4 ms. Not reopened.
- **HDR display output (HDR10 or scRGB swapchains).** Missing (status 6). wgpu 30's surface colour-space support is not something the desktop-first targets can rely on yet, and no game or user has asked for it. Revisit when wgpu exposes surface colour spaces on DX12 and Vulkan.
- **Replacing the forward+ renderer with a deferred or visibility buffer.** The prepass, forward lighting and per-model shading fit how shading-model-heavy the material system is (skin, hair, cloth, toon). Nothing measured points to the G-buffer path, and the AAA doc's visibility-buffer note is gated on the 1.45 ms occlusion ceiling.
- **Splitting `render-types/src/graphics.rs` (2,887 lines).** Most of it is presets, `effective` and their tests, and it is cohesive. It is lower value than EA02-15.
