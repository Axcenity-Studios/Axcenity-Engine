---
date: 2026-12-26
history: Terrain page notes the Coast tool's cliff blocks
pages: Engine-Systems/Terrain
by: Claude
---
- **A cliff's face built from rock blocks** (`terrain` `coast_rocks.rs` `cliff_rocks`, `lay_soil`, `CoastRock`, `RockPlace`; `editor` `app/terrain/coast_rocks.rs`): a heightfield's face is only as sharp as its sample grid and smooth between, so the Coast tool builds a cliff's face from the debris generator's Crags in columns (a quarter narrow slabs, the rest one to three blocks high, each out in front of the face by its own amount), sized by the cliff's height there, with a wet band of low dark blocks along the waterline and rubble, and lays the soil over the top blocks to a ragged edge, all in a `Cliff Rocks` model in the same undo step. Rocks standing on the rim (the first version) read as boulders glued on. Blocks use the generator's Low detail and two wide shapes and a narrow one, reused and turned, for cost. `docs/terrain.md`. Also: a cliff's sea floor is dug with sides as steep as its face past its ends (`coast.rs`; 1 in 3 there cut a ramp a hundred units long through the top of a cliff beside it), and the soil slopes from a higher top block over a lower neighbour (`SOIL_SLOPE`), both found by walking a character over it.
