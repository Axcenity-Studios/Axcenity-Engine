---
date: 2026-12-23
history: Terrain notes the Deciduous Forest biome and the built-in ground plants
pages: Engine-Systems/Terrain
by: Claude
---
- **Deciduous Forest biome: a leaf-litter ground, real ground plants and forest debris in one step** (editor `terrain_studio/biomes.rs` `DECIDUOUS_FOREST`, `scatter.rs` `DECIDUOUS_FLOOR_SET`, `grass.rs` `WOODLAND_GRASS`, new `app/terrain/plants.rs`, `app/debris.rs` `built_in_debris`; new `assets/plants/` (nine glTF plants built by `bake.py` in Blender from CC0 Poly Haven and ambientCG photographs) and the `leaf_litter` ground set; Paul's biome reference sheets, 2026-12-23: nature that doesn't look like plastic). Ferns, wood sorrel, oak seedlings, 3D drifts of fallen oak leaves, hummocked moss cushions and fallen twigs are models with their own `_LOD1`/`_LOD2` cards that sway, dry with the season and take snow through their materials' `extras`; the editor embeds them and writes those a rule names into the project, and makes the Rocks and wood generator's forest sticks and stones the same way. **Decision:** plants are fixed glTF models made offline, not a generator in the engine like Tree Studio's, because small ground plants need photographed fronds and leaves more than parameters; the biome keeps to seven rules since a terrain draws at most 16. `docs/terrain.md`, `assets/plants/README.md`.
