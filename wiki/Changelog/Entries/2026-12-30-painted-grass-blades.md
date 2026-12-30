---
date: 2026-12-30
history: Painting a grass layer with the Paint brush grows Wild Meadow grass blades where it's painted
pages: Engine-Systems/Terrain
by: Claude
---
- **Painted grass grows blades** (`editor/src/app/terrain/grass_blades.rs`, `terrain_studio/tool_settings.rs`). A beginner who made ground, painted the Grass layer and dug a lake got no grass blades anywhere: blades came only from the Plants step, biomes or world presets. Now a Paint stroke of a grass layer also paints the Wild Meadow grass type under the same brush, adding that painted grass layer in the same undo step the first time; Shift with a grass layer picked erases the blades with the paint. One tick in the Paint brush's options, **Grow grass blades where you paint** (on by default, shown while a grass layer is picked), turns it off. Saved scenes are unchanged until someone paints grass; the Grass detail setting thins the blades as it does all grass. Tests in `app/terrain/grass_blades_tests.rs`. `docs/terrain.md`.
