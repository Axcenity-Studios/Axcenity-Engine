---
date: 2026-12-30
history: New lakes and rivers take a dark green-brown Pond look instead of steel blue
pages: Engine-Systems/Terrain
by: Claude
---
- **A new lake or river is pond-coloured, not steel blue** (`core/src/water/presets.rs` Pond, `editor/src/app/terrain/water_looks.rs`). Painting water with the Lake brush or digging a river on a terrain whose water look is still the default gives it the new Pond preset's colour, clarity, silt and depth tint (dark green-brown, the bank seen only near the edge, the rest mostly sky), in the same undo step; a look set by hand is kept and the waves are left to water's size. The coast's Coastal Sea look goes through the same check (`preset_if_default`). One look per terrain, so whichever water came first sets it. Tests in `app/terrain/tests.rs` and `rivers_tests.rs`. `docs/terrain.md`, `docs/rendering/water.md`.
