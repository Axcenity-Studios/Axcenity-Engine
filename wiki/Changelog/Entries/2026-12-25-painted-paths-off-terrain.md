---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Painted paths show off the terrain** (`procedural` `bare_paths.rs`, `editor` `app/roads.rs`): a Footpath, Trail, Gravel Road or Dirt Road is only paint, so on a part or past a terrain's edge it didn't show (Paul's "footpath not showing"). Where no terrain lies under its line (or the terrain is over 0.5 under it) it lays a thin "Strip" of gravel or earth in the terrain's own maps (`GravelPath`/`DirtPath` material files). A path that follows the ground over a part with terrain beneath still reads the terrain; reading parts' tops is the next change.
