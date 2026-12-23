---
date: 2026-12-23
history: Weathering on painted parts: Rendering note
pages: Engine-Systems/Rendering
by: Claude
---
- **Weathering on painted parts** (`render` `TerrainLayers::aging`, terrain uniform `aging`/`aging_place`; `scene` `aging.rs` per-layer `Aging`; Paul 2026-12-23, scene paint stage 4). A painted part is drawn by the terrain pipeline, which ignored Weathering. Now each layer ages by its own material (moss on painted brick, rust on painted metal), blended by the layers' shares and passed to `aging.wgsl`'s `aged_by` once in `fs_terrain`. **Decision:** `aged` (it reads the material uniform) moved to `shader.wgsl` and `weathered_wood` to `aging.wgsl`, so `aging.wgsl` needs only clouds and lighting and the terrain shader includes it. The ground is always set for painted layers (the scope's, else the part's bottom), since the terrain pass has no item bottom. **Decision:** a model's paint mask is sliced in depth (`MODEL_SLICE` 0.5 units, `TileKey::z`, saved as `SP2:`), so a MeshPart's surfaces behind each other that face the same way keep their own paint; part masks keep one grid a side (`SP1:`). See [Rendering](../../Engine-Systems/Rendering.md).
