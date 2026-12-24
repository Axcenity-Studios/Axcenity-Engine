---
date: 2026-12-24
history: Terrain notes biome pools and floating scatter rules
pages: Engine-Systems/Terrain
by: Claude
---
- **The Swamp digs its own pools; floating rules; a taiga needle carpet and moss drifts; warmer dunes** (Paul's notes on the taiga, swamp and dune renders, 2026-12-24). New `terrain::pools` (`dig_pools`): a biome preset with `pools` lowers soft hollows into where it covers and fills them with painted water a little below the old ground, in the same undo step as the biome (a whole-world step, since a tree step can't undo heights). ScatterRules now see painted water as well as the flood: without `Underwater` they keep off it, and the new `Floats` property places only on water, lifted to the surface (duckweed); a chunk is placed again when its painted water changes. New plants `MossDrift` (lobed drifts breaking into tufts, instead of round pads) and `NeedleCarpet` (3D fallen needles), the needle and dune grounds regraded warmer, duckweed with a soft rim and less shine, lighter twigs; the Desert world preset now lays Desert Dunes over its generated dunes. **Decision:** dune relief stays the landscape generator's, not the biome's: a biome covers ground and only the Swamp's pools change heights. `docs/terrain.md`, `assets/plants/README.md`.
