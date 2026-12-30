---
date: 2026-12-30
history: Terrain page notes the turf over the ground's edge behind a cliff's top and the rock paint taken off it
pages: Engine-Systems/Terrain
by: Claude
---
- **No grey shelf behind a cliff's turf** (`procedural` `cliff_face/relief.rs` `rim`, `TURF_OVER`, `TURF_BACK`; `terrain` `coast_rocks.rs` `clear_rim_paint`, `RIM_PAINT_BACK`; `editor` `app/terrain/coast_rocks.rs`): the ground's first metre behind the soil's edge drops steeply to the face or into a notch, so the cliff's rock paint showed there with no grass. The turf now lies level just over the ground 3.2 units back from the soil's edge, then runs down under it, with grass standing on it, and covers the ground behind where it is pulled back to show the bank; the editor takes the cliff's paint off that strip. The ground's shape is untouched. Walks over the notches (2 and 3 in) and along the rim reach the far end. `docs/terrain.md`.
