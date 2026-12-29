---
date: 2026-12-29
history: Grass: lawns have slow drier and damper patches
pages: Engine-Systems/Terrain
by: Claude
---
- **Lawn patches** (`lawn_patch_tint`, the same block in terrain.wgsl and grass.wgsl, checked by `the_lawn_starts_and_is_full_where_the_grass_shader_says`): value noise about 6 and 15 units across tints a lawn's ground and its blades toward `LAWN_PATCH_DRY` (yellower, lighter) or `LAWN_PATCH_DAMP` (darker), so far blades keep the ground's colour there. The old ±10% shade patches are now ±5% under a metre across (`LAWN_PATCHES`), and `LAWN_ROOT_COLOR` and `LAWN_TIP_COLOR` are 6% darker. `docs/rendering/grass.md`.
