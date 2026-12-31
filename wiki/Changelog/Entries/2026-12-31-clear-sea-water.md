---
date: 2026-12-31
by: Claude
---
- **Clear sea water by depth** (`render` water.wgsl `WATER_PURE`, `water_crossing`, the sunlight's way down to what's under, `facing` reflection; terrain.wgsl submerged darkening and caustics; `scene` terrain water untinted; `core` Coastal Sea clarity 80 and a trace of silt, no depth tint, Open Ocean clarity 120, new Northern Sea preset): a terrain's water no longer draws everything under it a third darker (the default part grey, 0.64); water never soaks up less than pure water does, red first, and the light lighting the bed crosses the water on its way down too; sand under water darkens less than damp sand and gets bright ripples of sunlight under waves; seen at a slant, the sky is reflected off the faces of the waves turned toward the eye. A beach's first metres are clear over pale sand, turquoise a metre or two down and blue-green deeper; the Northern Sea is the grey choice. `docs/rendering/water.md`, `docs/terrain.md`.
