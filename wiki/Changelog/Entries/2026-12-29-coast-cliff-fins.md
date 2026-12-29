---
date: 2026-12-29
history: Terrain page notes the cliff's fin face, fracture pieces, scree, turf lip and far copy
pages: Engine-Systems/Terrain
by: Claude
---
- **Cliff face as fins the whole height, drawn broken up, with scree, a turf lip and a far copy** (`terrain` `coast_rocks.rs` `Fin`, `rhythm`, `RockPlace::Scree`/`Talus`, `scree_height`, `paint_scree`, `TOP_STONE`, `TURFED_RECESS`/`TURFED_GULLY`, `clear_faces`, `lay_soil`, `hole_walls`; `coast.rs` `foot_scree`; new `coast_turf.rs` `turf_lip`; `procedural` `cliff_face.rs` `drawn`, `turf_models`, new `cliff_face/fracture.rs` `local_blocks`; `editor` `app/terrain/coast_rocks.rs`): one rock a fin from top to water, in a rhythm of narrow groups, gullies, buttresses and plain fins, some broken high with a ledge under; drawn broken by long joints with crushed bands and a broken foot (collision stays the plain solids, `CliffFace_LOD1` far away); every face looking up weathered darker; a straight 35-degree scree of sunk, uncollided stones in places; a 20–40 cm turf lip overhanging the edge; narrow slots bridged at the top; the foot's low ground painted with gravel; the terrain cut open where it would hang as a wall of soil beside a rock (`hole_walls`); the turf in the terrain's grass and dirt photographs. A walker goes the whole rim at full speed. 20,900 drawn triangles a 52 m cliff, 173 collision pieces. `docs/terrain.md`.
