---
date: 2026-12-29
history: Grass and the first Play: pipelines built in the background, not in the frame
pages: Engine-Systems/Terrain
by: Claude
---
- **The grass is made ready before the first stroke** (`render/src/renderer/grass.rs` `Warming`, `ScenePipeline::grass_warming`). On the reference PC's first launch the first Grass stroke on a new terrain stalled 1.75 s while the frame built the grass's five pipelines. A shown view now builds them on a thread of its own (`gpu::build_quietly`) from the first frame with a terrain, keeps the pass once it's made (it used to go with the last grass field), and leaves grass out for a frame or a few if it comes before the pass is ready, instead of waiting. `docs/rendering/grass.md`.
- **The first Play no longer builds three pipelines in its click** (`render/src/renderer/lit_pipelines.rs` `quiet_order`). A shown view's background now builds the standard kind's usual lit slots before every other kind's, so the character's double-sided clothes have their pipeline and its skin and hair have a stand-in when Play starts. Before, the click's frame built the standard `Whole(true)`, the skin's `Whole(true)` and the hair's `Prefilled(true)`: about 3 s of the first Play's 4.5 s on the reference PC's first launch. `docs/rendering/performance.md`.
