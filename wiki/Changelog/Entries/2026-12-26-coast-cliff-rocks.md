---
date: 2026-12-26
history: Terrain page notes the Coast tool's cliff rocks
pages: Engine-Systems/Terrain
by: Claude
---
- **Rocks on a cliff's top and face** (`terrain` `coast_rocks.rs` `cliff_rocks`, `CoastRock`, `RockPlace`; `editor` `app/terrain/coast_rocks.rs`): a heightfield's top edge is only as sharp as its sample grid and can't overhang, so the Coast tool stands the debris generator's granite Outcrops (its Snow look with no snow) in groups along a cliff's top edge, most of their height sunk into the land and leaning out (a third of them well out past the edge, hanging over the face), and against its face, sized by how high it stands there, in a `Cliff Rocks` model in the same undo step. Shaping again takes away the rocks within its band first. `docs/terrain.md`.
