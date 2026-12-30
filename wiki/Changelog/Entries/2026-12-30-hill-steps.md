---
date: 2026-12-30
history: Roads: a steep footpath, trail or concrete path lays steps a character walks up smoothly
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Steps on a hill** (`procedural/src/hill_steps.rs`, `TerrainPath.HillSteps`). A path people walk (no wider than 8 units, no curbs or sidewalks, painted or concrete) now lays a flight of even steps about 150 mm high wherever it climbs steeper than 1 in 7: landscape timbers holding treads of the path's own gravel or earth on a painted path, cast concrete steps on a concrete one. Each step's front is where the ground reaches halfway up its riser, so the treads lie half cut into the hillside as real park steps do, even where a hill eases in and out (spacing them evenly left the top ones buried and the bottom ones standing proud). **Decision:** the steps don't collide; an unseen slab along their front edges (`StepsRamp`) is walked on, as a floor plan's smooth stairs are, so a character goes up and down in one smooth slope (gameplay test `a_character_walks_up_and_down_a_footpaths_hill_steps_smoothly`). `docs/architecture/splines.md`, Steps on a hill. [Splines and procedural](../../Engine-Systems/Splines-and-Procedural.md)
