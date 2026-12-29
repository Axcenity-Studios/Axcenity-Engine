---
date: 2026-12-28
history: Procedural page notes the Crag rock kind
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Crag, a block of cliff** (`procedural` `debris/recipe.rs` `Kind::Crag`, `debris/rock.rs` `RockShape::corner` and `joints`): a tall rock with flat faces, corners broken rather than worn round, a slanted top and shallow vertical joints, for building a cliff face from blocks stepping in and out. The surface is found along rays from the rock's middle, so a deep, narrow joint stretched triangles across its far side (smeared streaks); joints are kept shallow for their width, and a test holds stretched triangles under 0.5%. `docs/editor/debris.md`.
