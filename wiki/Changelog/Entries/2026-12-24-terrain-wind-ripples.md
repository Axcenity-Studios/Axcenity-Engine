---
date: 2026-12-24
history: Terrain: wind ripples drawn per layer
pages: Engine-Systems/Terrain
by: Claude
---
- **Wind ripples drawn on terrain layers** (`render` `terrain_ripples.wgsl` `layer_rippled`, `draw_list.rs` `Ripples`; `scene` `terrain.rs` `ripples_in_wind`): a TerrainLayer's `RippleStrength` (0 off, the default) draws shallow wind ripples over its maps at up to three sizes, bent, forking and broken up, across the wind (`RippleDirection`, or the Workspace's `GlobalWind` while it blows), swinging round slopes, gone on steep (`RippleMaxSlope`) and lee faces, faded out by pixel size so nothing shimmers. Paul's round 9 dunes had ripples baked into the sand texture, far too deep and even; Desert Dunes' Dune Sand is now plain sand (Sand 02, its footprinted relief replaced by its grain) with drawn ripples, which cost 0.12 to 0.27 ms a frame on Paul's PC, and the Sand and Snow presets bring them too. **Decision:** a layer setting rather than a texture, so any sand, snow or beach can use it and old projects draw as before. `docs/terrain.md`.
