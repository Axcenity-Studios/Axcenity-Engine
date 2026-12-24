---
date: 2026-12-24
history: Terrain notes the Taiga Forest, Swamp and Desert Dunes biomes
pages: Engine-Systems/Terrain
by: Claude
---
- **Taiga Forest, Swamp and Desert Dunes biomes, each with its own ground and plants** (editor `terrain_studio/biomes.rs` `TAIGA_FOREST`, `SWAMP`, `DESERT_DUNES`, `scatter.rs` `TAIGA_FLOOR_SET`, `SWAMP_SET`, `DUNE_SET`, `grass.rs` `REEDS`; Paul's biome reference sheets, 2026-12-23, the first batch after the deciduous forest). Three new CC0 ground sets (`needle_litter`, `swamp_mud`, `dune_sand`, the sand graded to a desert's tan in `assets/terrain/textures/bake.py` `GRADES` and laid on a 20-unit tile so its ripples are to scale) and seven new plants in `assets/plants/` (sedge tuft, dune grass, cattails, duckweed, pine cones, bilberry, spruce seedling), each with `_LOD1`/`_LOD2` copies, wind and season keys. A biome still can't add standing water, so the swamp is wet mud until the terrain's water is added. `docs/terrain.md`, `assets/plants/README.md`.
