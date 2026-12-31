---
date: 2026-12-30
history: The Coast tool makes a sea on a terrain with no water, lowering one side of the line; Fill the low ground says what it would drown; each studio step keeps its own brush size
pages: Engine-Systems/Terrain
by: Claude
---
- **A sea from dry land** (`terrain/src/sea.rs`, `editor/src/app/terrain/coasts.rs`, `terrain_studio/coast.rs`, `terrain_studio/water.rs`). In a beginner's walk the only way to a coast was Fill the low ground, which put a flat new terrain under water whole, with the lake, river, path and lawn made on it, and the Coast tool was greyed until then. Now on a terrain with no water yet the Coast tool makes the sea too: the side of the clicked line by the nearer edge (or the lower side, or the other one with **Put the sea on the other side**) is lowered under a new water level 2 units under the line's ground, shown dashed first, and the flood, the lowered ground and the beach, cliff or quay are one undo step. Fill the low ground's preview says what it would cover that was made (painted ponds and rivers, trees and other pieces), and over 35% of the terrain offers **Make a sea along one side** before **Fill it anyway**. Each studio step also keeps its own brush size, so the Lake brush no longer starts at Raise's. Tests in `sea_tests.rs` and `app/terrain/coasts_tests.rs`. `docs/terrain.md`.
