---
date: 2026-12-31
history: Terrain page notes the wet band measured from the waterline between samples
pages: Engine-Systems/Terrain
by: Claude
---
- **Torn surf foam and a smooth wet band** (`render` water.wgsl `water_shore_surf`, lighting.wgsl `foam_lace`'s `thick`, terrain.wgsl `terrain_shore`'s ragged noise; `terrain` `shore::shore_samples_surfed`): the foam behind the surf line lies in broad holed patches that tear apart and thin out further from it, instead of a thin web of cracks; the wet band on a beach is measured from where the waterline falls between samples and the noise roughening its edge is turned off the sample rows, so from the editor's height its edge no longer runs in steps. `docs/rendering/water.md`, `docs/terrain.md`.
