---
date: 2026-12-30
---
- **Software GI leaves out small plants, with switches for more** (`render` `ray_soft.rs`, `ray_soft.wgsl`): plants (items that sway or are painted or scattered with a cull distance) under 2 units round are left out of the software scene (`LeftOut`, `SMALL_PLANT_RADIUS`). To measure on the owner's forest (trees and bushes, nothing that small): `AXCENITY_SOFT_GI_SMALL_RADIUS`, `AXCENITY_SOFT_GI_PLANT_REACH` and `AXCENITY_SOFT_GI_STAND_INS_FROM`, the last tracing plants by a 12-triangle box over the crown that lets through as much light as the leaves (`stand_in`; the item's pass share of 256 replaces the cut-out flag in ray_soft.wgsl). `RenderStats::gi.small_plants`, `--bench`'s `software GI plants left out`. `docs/rendering/ray-tracing.md`.
