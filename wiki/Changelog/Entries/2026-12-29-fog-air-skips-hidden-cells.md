---
date: 2026-12-29
---
- **The fog's air skips rays behind what the camera sees** (`render` `ray_shadows.wgsl` `cs_air`): LE3 traced 4 rays toward the sun from each of the fog grid's 921,600 cells within reach, 3.7 million rays a frame, behind the ground and trees too. On the owner's forest project, with hardware ray tracing on at 1080p, that was 2.83 ms of ray traced shadows' 6.65 (2026-12-29, split with `AXCENITY_RAY_STEP_TIMES`). A ray whose point lies behind the surface seen there (the prepass depth) is now left out, and a cell wholly behind keeps one ray, for gaps between the samples and the fog's filtering. `docs/rendering/ray-tracing.md`.
- Measuring switches `AXCENITY_FOG_AIR_HIDDEN=0` (trace the hidden rays again) and `AXCENITY_FOG_AIR_TURNS_FROM=<units>` (far cells trace one of their 4 points a frame, in turn; off unless set), to time both on the desktop before far cells' turns are made the default.
