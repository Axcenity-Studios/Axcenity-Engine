---
date: 2026-12-30
history: A new lake's or river's waterline wanders a little across its bank instead of one smooth curve
pages: Engine-Systems/Terrain
by: Claude
---
- **A new lake's or river's waterline wanders** (`terrain/src/waterline.rs`, `editor/src/app/terrain/water_edge.rs`). After a Lake brush stroke or Dig River, the ground near the waterline of the water that step added moves up or down by at most 0.4 units, by a smooth 10-unit noise, so the water's edge has small bays and spits rather than following one contour. Only the bank's face moves (within 0.8 units of the water's level, less further from it, 2 cells from the new water), in the same undo step. Ground within 2 cells of water already there, the flood's shore, ground a road laid, and ground under an anchored, colliding part or within 2 units of it (a floor plan, a road piece, a ferry slip) stay exactly as they were, and the painted water's edge is never lowered under the water, so the water still ends on the ground. Tests in `terrain/src/waterline_tests.rs` and `app/terrain/water_edge_tests.rs`. `docs/terrain.md`.
