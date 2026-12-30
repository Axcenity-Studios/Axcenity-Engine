---
date: 2026-12-30
history: Painting a grass layer with the Paint brush grows grass blades there, Short Grass unless another kind is picked beside the brush
pages: Engine-Systems/Terrain
by: Claude
---
- **Painted grass grows blades** (`editor/src/app/terrain/grass_blades.rs`, `terrain_studio/grass.rs` `PaintedBlades`, `terrain_studio/tool_settings.rs`). A beginner who made ground, painted the Grass layer and dug a lake got no grass blades anywhere: blades came only from the Plants step, biomes or world presets. Now a Paint stroke of a grass layer also paints a grass kind under the same brush, adding that painted grass layer in the same undo step the first time. The kind is a picture choice beside the brush, **Grass blades**: None, Lawn, Short Grass (new, last of `GRASS_PRESETS`: ankle-high, no flowers; the default, so a yard doesn't become a wildflower field) and Wild Meadow, the last one picked remembered. A new kind changes only new strokes and takes the place of grass it's painted over; the blades fade over the whole brush so a patch's edge thins out; Shift with a grass layer picked erases the blades with the paint. Saved scenes are unchanged until someone paints grass; the Grass detail setting thins the blades as it does all grass. Tests in `app/terrain/grass_blades_tests.rs`. `docs/terrain.md`.
