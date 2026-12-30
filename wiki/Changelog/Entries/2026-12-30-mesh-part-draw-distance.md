---
date: 2026-12-30
history: MeshParts get a DrawDistance; a cliff's grass ends where the ground's grass does
pages: Engine-Systems/Terrain
by: Claude
---
- **A MeshPart can end at a distance** (`core` `class.rs` MeshPart `DrawDistance`; `scene` `draw_list.rs` `drawn_within`; editor `app/terrain/coast_rocks.rs` `lip_draw_distance`): a part's `DrawDistance` (units, 0 at any distance) ends its drawing there, fading over the last tenth, the nearer of it and its model's own `drawn_within` counting. The Coast tool's `Cliff Plant` parts (thousands of grass tufts over a cliff's turf since the rim grass) take it: grass 200, as far as the ground's grass draws by default, sedge 250 and shrubs 300. Drawn at any distance, they took a far view of the coast check's cliff from 1.34 to 1.84 million triangles; with it, 1.61 million, with no change to be seen. The plant files stay as they are, as painted grass and edge weeds use them too. `docs/scripting/api-mesh.md`, `docs/terrain.md`, `docs/rendering/pipeline.md`.
