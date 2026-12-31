---
date: 2026-12-30
history: Terrain page notes the grass over a cliff's turf, its wavering front and the rock's texture where the top steps
pages: Engine-Systems/Terrain
by: Claude
---
- **A cliff's rim grassed to the edge, its front wavering, the rock under it unstreaked** (`procedural` `cliff_face/relief.rs` `rim`, `TURF_STEPS`, `TURF_WAVE`, `crumbled`, `CRUMBLE_DIP`, `TUFT_STEP`, `TUFT_SCALE`, `TUFTS_BACK`, `HANGING_SHARE`, `SIDEWAYS`; `cliff_face.rs` `TURF_TINT`): there is no ground under the turf's front (the rock's top and the air over the face), so its outer metre or two had no grass and read as a mat laid on the cliff. Grass tufts as tall as the ground's grass now cover the whole turf, from a hand's width short of its front back to where the ground's grass grows thick, with a few hanging down over the front, and the turf is a shade greener. Its front wavers a hand's width between columns (three sections a column, not straight pieces) and dips in a few places where the soil has crumbled. Where the top steps up or down, the rock's texture is laid across the face's depth, not along the line, so it no longer runs in long grey streaks under the turf. Walks over the notches and along the rim reach the far end; the grass costs about a third more triangles at the photograph's angle and no draws. `docs/terrain.md`.
