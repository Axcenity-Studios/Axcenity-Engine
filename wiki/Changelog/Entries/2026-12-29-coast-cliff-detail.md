---
date: 2026-12-29
history: Terrain page notes the cliff blocks' stone, chips, gravel foot and lip plants
pages: Engine-Systems/Terrain
by: Claude
---
- **Cliff blocks: fractured stone, chipped edges, tight cracks, a gravel foot and plants over the lip** (`procedural` `cliff_stone.rs` `stone_maps`, `STONE_VERSION`, `cliff_face.rs` `STREAK_SHARE`; `terrain` `coast_rocks.rs` `block_cuts`, `Crack`, `coast.rs` `foot_beach`, `Coast::foot_paint`, new `coast_plants.rs` `lip_plants`; `editor` `app/terrain/coast_rocks.rs`, `terrain_studio/coast.rs` `foot_layer`): the stone's maps are slabs between near-vertical fractures with the rock photograph's grain, every front edge is chipped at its ends, a crack across a column is one line both blocks reach (no wedge gaps), the scree in stretches is a 5-unit strip of gravel just over the water with fallen slabs on it in place of the wet band, built-in grass, sedge and shrubs stand along the soil's edge and on ledges, about a quarter of the blocks (was half) have a stain, and the soil's ragged edge over a top block is read at its front, so no lone sample of soil stands in front of the rock (`lay_soil`; one held a character up). `docs/terrain.md`.
