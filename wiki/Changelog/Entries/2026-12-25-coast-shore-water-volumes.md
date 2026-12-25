---
date: 2026-12-25
history: Terrain page notes that a wet shore follows WaterVolumes too
pages: Engine-Systems/Terrain
by: Claude
---
- **A sea laid as a WaterVolume wets its coast** (`terrain` `shore::shore_samples_beside`; `core` `water::StillVolume`; `scene` `terrain.rs` `shore_field`, `volumes_over`): a TerrainLayer's wet shore and its colour under water now follow a WaterVolume over the terrain as they follow its flood and painted water. Only ground inside the box's turned footprint and under its top counts as in its water, so a box's sides standing on dry land wet nothing. The field is made again when a volume over the terrain moves, grows or turns, and is still skipped when no layer has a shore. Agreed with the water thread (`SHORE_FOLLOW` and the gloss unchanged). `docs/terrain.md`.
- **Ground lower than water beside it is dry** (`shore::shore_samples_beside`): ground not in any water but below the nearest water's level (past the bank of a river running along a slope) counts as that far over it, not under it, so it isn't drawn soaked with water standing on it; and a wet shore reaches across flat ground no further than up a 1 in 10 slope (`LEAST_RISE`); a wet shore only darkens and takes a slightly smoother film, never a standing-water surface (terrain.wgsl `terrain_shore`: it mirrored the sky in blue patches along banks, glared at a spring and speckled the swamp's mud). `docs/terrain.md`.
