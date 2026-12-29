---
date: 2026-12-29
---
- **Far shadow cascades take turns by what they cost, not only by how many casters** (`render` `renderer/types.rs` `FarCascadeCost`, `scene.rs` `schedule_cascades`): the two farthest sun cascades took turns only past 12,000 casters, so a scene of a few big casters drew all four every frame. The owner's new project (512-unit terrain, 1,190 items) spent 7.6 ms of GPU a frame in cascades 3 and 4 at Ultra (2026-12-29). They now also take turns when they took over 3 ms together where the GPU is timed, or drew over 2 million shadow triangles (back to every frame under 1.5 ms and 1 million). Each cascade's last time and count are kept while it waits its turn. `docs/rendering/performance.md`.
