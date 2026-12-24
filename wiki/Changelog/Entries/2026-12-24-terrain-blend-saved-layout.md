---
date: 2026-12-24
by: Claude
---
- **Two saved-layout tests know about `TerrainBlend`** (`crates/project/`). Parts have saved `TerrainBlend` since #1188, so the hand-written layout in `world_file/tests.rs` lists it, and the primitives sample (`crates/samples/projects/primitives/world.json`), which doubles as the reference for the saved layout, is in saved form again. No engine code changed.
