---
date: 2026-12-30
history: A pond's bank plants no longer line a sea made later; a beach tapers at its line's ends; a dry-land sea's shore is a bank, not a step
pages: Engine-Systems/Terrain
by: Claude
---
- **A new sea's shore** (`procedural/src/terrain_scatter.rs`, `terrain/src/coast.rs`, `terrain/src/sea.rs`). In the review of the sea made on dry land, the pond's reeds lined the sea's beach, and the beach stopped square where the clicked line ended, against a 4-unit step down into the sea. ScatterRules have a new `PaintedWaterOnly` property: only painted water (ponds, lakes, rivers) counts for the rule, so it keeps off the terrain's own water and its shore is a painted water's. The Lake brush's and River tool's bank plants have it on, so a pond keeps its reeds and a sea gets none. A beach now narrows to 0.3 of its width over its last 30 units, its sand with it, and a sea made on dry land falls from the land through a bank 16 units wide. Tests `a_rule_of_painted_water_only_keeps_off_the_sea_and_its_shore`, `a_beach_narrows_toward_its_ends`, `sea_tests.rs`. `docs/terrain.md`.
