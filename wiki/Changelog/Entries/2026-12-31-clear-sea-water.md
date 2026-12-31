---
date: 2026-12-31
history: Terrain page notes the wet band measured from the waterline between samples
pages: Engine-Systems/Terrain
by: Claude
---
- **Clear sea water by depth, softer surf foam and a smooth wet band** (`render` water.wgsl `WATER_PURE`, `water_crossing`, `water_shore_surf`; lighting.wgsl `foam_lace`'s `thick`; `core` Coastal Sea clarity 40, pale silt 0.03, no depth tint, Open Ocean clarity 60, no depth tint; terrain.wgsl `terrain_shore`'s ragged noise turned off the sample rows; `terrain` `shore::shore_samples_surfed`): water never soaks less than pure water does, red first, so clear water over pale sand goes from nearly unseen at the edge through light turquoise to blue-green with depth, and the sea looks take their colour from that instead of a painted tint (murkier looks, lakes, rivers, ponds and harbors, are unchanged); the foam behind the surf line lies in broad holed patches that tear apart and thin out further from it, instead of a thin web of cracks; the wet band on a beach is measured from where the waterline falls between samples, so from the editor's height its edge no longer runs in steps. `docs/rendering/water.md`, `docs/terrain.md`.
