---
date: 2026-12-23
history: "Terrain blending: parts' TerrainBlend, chunks' ground heights, the blend pass"
pages: Engine-Systems/Terrain, Roadmap/Known-Limitations
by: Claude
---
- **Rocks and walls blend into the terrain they stand in** (`core` `TerrainBlend` on Part and MeshPart; `scene` `terrain.rs` `chunk_ground` (a chunk's heights as a third texture beside its weights), `draw_list.rs` `terrain_blend`; `render` `Material::terrain_blend`, `TerrainSurface::ground`, `TerrainGround`, `terrain_ground_texel`, new `renderer/terrain_blend.rs` and `terrain_blend.wgsl`, `terrain.wgsl` `blended_layers` (split out of `fs_terrain`) and `terrain_triplanar`; editor Blend into Terrain sets 0.75 on parts on the ground; Paul's list of 2026-12-23). A blended part is drawn again after the solid items, once for each terrain chunk under it, in that chunk's layers, snow and lighting where it meets the ground, fading out over its `TerrainBlend` height along a ragged edge. Still, unposed solid items of the standard material only; ray traced reflections and probes see it unblended. Docs: `docs/rendering/terrain-blend.md`.
