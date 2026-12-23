# Desert Homestead water: frame cost findings (2026-11-26)

A measurement session on Paul's Desert Homestead project, kept from a session hand-over note (`HANDOFF.md`, removed 2026-12-23). Nothing about water was changed in that session: Paul asked for this report before any defaults change, and his rule stands that picture quality is never traded for frame rate.

**Since then:** finding 1's main cause is gone. `WaterMode::traces_rays` (`crates/render/src/renderer/water.rs`) now also needs ray traced reflections switched on, not only a device with ray queries. The other findings were not re-measured; the file and line numbers below are as of 2026-11-26.

## Water findings (Desert Homestead's painted river at x ≈ −118, still tool, 1920 × 1080, owner's Ultra + TAA, frozen copy, pinned)

| | GPU water in view / away | Frame thread (CPU) in view |
|---|---|---|
| No ray-query device | 9.6 / 7.8 ms | 4.2 ms |
| Ray-query device, every RT effect off | 13.1 / 10.2 | 9.2 (RayScene 3.1, Submit 1.0) |
| Same, reflections Medium or Low | 9.4 / 7.8 | 4.2 |
| Every RT effect on | 28.2 / 24.3 | 10.1 |

1. **Main cause**: `WaterMode::traces_rays` (`crates/render/src/renderer/water.rs:75-77`) needs only a device with ray queries (`render-types/src/graphics.rs:1312`), not any RT effect setting, and the mode is decided by water anywhere in the draw list, on screen or not (`water.rs:48-50`). So the whole ray scene (23,500 instances, TLAS rebuilt each frame) is paid: +3.2 ms GPU acceleration structures, +3.1 ms CPU RayScene.
2. **4-second stall**: the first frame with water builds every BLAS: 4,026 ms (RayScene 3,939, 1,495 meshes). A frame that traces nothing drops the ray scene (`ray_tracing.rs:795-797`), so water leaving the list (streaming, delete, undo) and returning repeats it.
3. **Water's own cost is moderate**: Scene pass 2.44 → 3.69 ms; the screen-space march is ~0.3 ms (Medium vs High). `fs_water` runs 7 waves, a 24 + 5 step march (`water.wgsl:293-299`), sun visibility and surrounding light twice (`water.wgsl:349-371`). With every RT effect on, RT AO (8–13 ms) and RT shadows (4–9 ms) dominate, water or not.
4. **Editor drag** (optimized build; the debug editor's scene side is slower): `WaterLevel` with painted water and flooding on rebuilds every painted chunk under a new mesh key each frame (`scene/src/terrain_water.rs:118-139`): Uploads 0.24 → 15.6 ms, frame 15 → 32 ms (no RT device), 25 → 42 ms (RT device), ray scene +22 meshes a frame, the old ones kept. With flooding off (the project now) Level rebuilds nothing. A Material-tab hand-over (`assets/src/lib.rs:713` bumps the generation; `scene/src/retained.rs:205-218` rebuilds every retained item) measured only +0.15 ms with flooding alone. **Not measured, a subagent's code reading only**: the water brush stamping every 0.05 s and rebuilding the chunk and 4 neighbours (`editor .../strokes.rs:319-322`), Terrain Studio sliders recording an undo step per frame (`edits.rs:1202-1216`), the `TracedWater` pipeline dropped on frames without rays (`water.rs:252-259`).
5. **Repetition**: waves are shader-only, 7 Gerstner waves, the longest twice the next, all within ±0.6 rad of one direction except the small ones (`water.wgsl:106-108`); defaults length 12, height 0.25, variation 0.6 (`crates/render/src/water.rs:44-53`). On the shallow river the swell rises above the banks. No water object or gizmo: a Part's material file, or Terrain Studio's Water section and brush.
6. **Not reproduced**: the owner's exact 195 → 40 FPS (the editor's Play wasn't timed; the still tool runs CPU and GPU one after the other). Next measurement if needed: the editor with `AXCENITY_FRAME_LOG=1` on a project copy, water in and out of streaming range (memory note's editor method).

