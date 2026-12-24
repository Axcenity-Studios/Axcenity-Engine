---
date: 2026-12-24
history: Terrain notes the dunes' far scrub and forests' fog start
pages: Engine-Systems/Terrain
by: Claude
---
- **Dune Scrub, and clearer air in forests** (Paul's notes on the round 5 engine shots, 2026-12-24). Desert Dunes gains a Dune Scrub rule: the same dune grass tuft, the same size, in loose patches 12 units apart, in its own file (its far levels' blades wider, so a tuft a few pixels across still reads as one) (`DuneScrub.glb`) whose material asks to be drawn out to 400 units (`axcenity_draw_distance`, a new glTF material extra, read into `ModelMaterial::draw_distance` and kept in cooked models). Painted models are drawn out to 120 units per unit of their size, so the ordinary tufts were gone some 200 units out and the midground ridges read as bare sand; these few stay, and the horizon stays clear. Adding a Deciduous or Taiga Forest biome now starts the world's Atmosphere fog 60 units out (`FogStart`, `BiomePreset::clear_air`) when it still starts at the camera, in the same undo step, and Output says so: looking toward the sun under a dark canopy, fog from the camera on scattered enough sunlight to grey out the mid-ground trunks and moss. A fog start set by hand is kept. `docs/terrain.md`.
