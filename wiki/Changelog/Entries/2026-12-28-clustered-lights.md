---
date: 2026-12-28
by: Claude
---

- **Lights are clustered, not only tiled** (`renderer/lighting.rs` `plan_lights`, `light_slice`; `lighting.wgsl` `tile_lamps`, `cluster_lamps`; `ray_shadows.wgsl` `lamps_cluster`): each screen tile's lights (now 64 px) are sorted into 24 slices of distance from the camera, √2 apart, so a far pixel loops over its own lamps. With tiles alone, a long lit hall's tiles near the vanishing point filled their 64 places with the near lamps in front, and the far end drew dark (an underground station 100 m long with a lamp every 3 m). Ray traced lamp shadows pick the same cluster as the shading, by the distance their mask keeps. Test `a_long_halls_far_end_keeps_its_own_lamps`.
