---
date: 2026-12-29
history: Terrain and grass: remove or thin any grass by hand
pages: Engine-Systems/Terrain
by: Claude
---
- **Thinned grass** (`TerrainData::thinned`, one byte a sample, none until something thins): how much of whatever grass grows at a sample was taken away by hand, multiplied into every GrassLayer's cover, so grass a layer grows over its whole ground can be taken away too. The Grass brush gets a Paint / Thin setting (`brush::Operation::Thin`, Leave percent, Shift brings it back), its Shift erase of all grass reaches layer grass, and right-click on grass in the Scene View has Remove grass here and Thin grass here. Saved as an optional `grass-thinned.png`, kept by undo and resizing, carried in network protocol 49 and Collaborate wire format 14. `docs/terrain.md`.
