---
date: 2026-12-29
history: Rendering page notes the shallows' light path and the wet sheen a swash leaves
pages: Engine-Systems/Rendering
by: Claude
---
- **Beach shallows show the sand, and the sand shines as a wave draws back** (`render` `water.wgsl` `WATER_IOR`, `lighting.wgsl` `SURF_PERIOD`, `shore_surge_angle`, `terrain.wgsl` `shore_swash`, `SWASH_*`): what's under the water is dimmed by its path along the view bent going in (at most 1.5 times the depth), not the straight line along the view (4 to 6 times it at a beach's low angles, so the first metre read as dark as the deep); sand under water is soaked dark, not darkened again as standing water; the swash runs up the lowest third of the wet band every 9 s in time with the surf line and leaves a shine that drains in 2.5 s. `docs/rendering/water.md`, `docs/terrain.md`.
