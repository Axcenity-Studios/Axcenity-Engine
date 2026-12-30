---
date: 2026-12-30
history: The first lake or river on a terrain plants reeds, sedge tufts and stones along its banks
pages: Engine-Systems/Terrain
by: Claude
---
- **The first lake or river plants its banks** (`editor/src/app/terrain/water_edge.rs`, `terrain_studio/scatter.rs` `BANK_SET`, `terrain_studio/water.rs` `bank_planting`). With Bank plants ticked in the Lake brush's and River tool's options (on by default), water on a terrain none of whose scatter rules keeps to the water adds Bank Stones, Bank Sedges and Bank Reeds, in clumps within 3 to 3.5 units of every water's edge, so the waterline isn't one clean curve. Same undo step as the water: `History::record_terrain_and_tree` lets a terrain step carry tree moves. Not on a terrain whose water has the Coastal Sea look. `docs/terrain.md`.
