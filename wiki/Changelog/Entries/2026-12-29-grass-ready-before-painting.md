---
date: 2026-12-29
history: Grass: the first stroke doesn't stall while its pipelines build
pages: Engine-Systems/Terrain
by: Claude
---
- **The grass is made ready before the first stroke** (`render/src/renderer/grass.rs` `Warming`, `ScenePipeline::grass_warming`). On the reference PC's first launch the first Grass stroke on a new terrain stalled 1.75 s while the frame built the grass's five pipelines. A shown view now builds them on a thread of its own (`gpu::build_quietly`) from the first frame with a terrain, keeps the pass once it's made (it used to go with the last grass field), and leaves grass out for a frame or a few if it comes before the pass is ready, instead of waiting. `docs/rendering/grass.md`.
