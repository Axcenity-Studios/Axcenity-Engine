---
date: 2026-12-28
history: Terrain and grass: mown grass, a height share beside cover
pages: Engine-Systems/Terrain
by: Claude
---
- **Mown grass** (`TerrainData::mown`, one byte a sample, none until something mows): how far a terrain's grass is cut down, sent to the renderer beside each GrassLayer's cover (`GrassGround::mown`, an `R8Unorm` texture, `grass_place.wgsl` `mown_at`) so tufts stand lower there. Saved as an optional `grass-mown.png`, kept by undo and resizing, carried in network protocol 46 and Collaborate wire format 13. A two-track road's wheel tracks mow the strip between the ruts to 40% of its height, and removing the road lets it grow back. Worlds nothing mows look exactly as before. `docs/terrain.md`, `docs/rendering/grass.md`, `docs/architecture/splines.md` (Wheel tracks).
