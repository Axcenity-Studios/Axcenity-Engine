---
date: 2026-12-31
history: Terrain page notes the foam lace the surf and the swash share
pages: Engine-Systems/Terrain
by: Claude
---
- **Lacy surf, foam up the sand and clear shallows** (`render` lighting.wgsl `foam_lace`; water.wgsl `water_shore_surf`, `WATER_SHALLOW_WAVES`; terrain.wgsl `shore_swash`, `SWASH_FOAM`, `SWASH_FOAM_LINGER`, `SWASH_FOAM_LACE`, `SWASH_DARKENING`; `core` Coastal Sea turbidity 0.015; `editor` `BEACH_SHORE` untinted under water): the surf's line is a nearly solid, wandering white edge along the whole wave with a lace of thin walls round holes trailing behind it (a smooth noise's ridges drew rings and whorls, and the line read as painted dashes); a thin foam edge rides the swash's front up the sand and stays at the top of its run for a moment as it drains; under the sheet the sand darkens and its ripples show, so at noon it mirrors a little sky instead of a flat grey film; the first metres of a sea are clear over the sand and turn blue-green with depth instead of grey-brown. `docs/terrain.md`, `docs/rendering/water.md`.
