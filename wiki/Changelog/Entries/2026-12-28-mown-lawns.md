---
date: 2026-12-28
history: Grass: mown grass grows as a lawn
pages: Engine-Systems/Terrain
by: Claude
---
- **Lawns** (grass mown past `GRASS_LAWN_FROM` 0.7, all lawn by `GRASS_LAWN_FULL` 0.82, `grass_lawn` in grass_field.wgsl): within the distance every tuft is drawn to, a lawn cell grows up to `GRASS_LAWN_TUFTS` (4) tufts, fewer farther off (`grass_lawn_near`). Only grass grows there (no weeds, flowers, seed heads or flopped dead blades), with no clumps or bare spots and no thatch. Its blades are 0.45 as wide near the camera, upright, cut to one height and spread evenly, and 1.3 times lighter (`GRASS_LAWN_LIGHT`). The draw pass reads the mown texture too (grass binding 2). The ground under a lawn takes 0.8 of the grass's colour from afar near the camera too (`under_grass`). This is carried in the grass cover texture's last channel while a terrain has fewer than four grass layers (`GRASS_LAWN_CHANNEL`), because a new terrain texture went over the 16 sampled textures a fragment stage may have. Farm-track strips (0.6) and unmown grass draw as before. `docs/rendering/grass.md`.
