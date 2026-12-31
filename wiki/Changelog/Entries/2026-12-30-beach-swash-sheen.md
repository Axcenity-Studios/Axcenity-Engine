---
date: 2026-12-30
history: Terrain page notes the shore field's surf and the swash's shared timing
pages: Engine-Systems/Terrain
by: Claude
---
- **The swash leaves a sheet of water on the sand, only beside waves** (`render` terrain.wgsl `shore_swash`, `SWASH_SHARE`, `SWASH_LOBES`, `SWASH_ROUGHNESS`, `SWASH_DRAIN`; lighting.wgsl `SURF_PERIOD`, `shore_surge_angle`; `ShoreField` samples' third number, the texture's blue; `terrain` `shore::shore_samples_surfed`, `ShoreWater`; `scene` `TerrainWater::chunk_surfs`, `terrain_water::shore_surf`): every 9 s, in time with the water's surf line, a thin sheet of water runs up the lowest third of a shore's wet band and draws back, mirror-smooth under it and draining over 2.5 s behind it, wettest at the water with nothing dry between the sand and the water, its front soft and in tongues. It follows the waves of the water nearest each sample: a calm pond's banks get none. PR 2037's first try ran on calm ponds too, left a dry strip at the water where its tongues fell short and stepped with the field, and was taken out. `docs/terrain.md`.
