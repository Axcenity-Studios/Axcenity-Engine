---
date: 2026-12-29
---
- **A new character stands on open ground, in view** (`editor` `spawning.rs`, `app/tree_ops.rs`, `viewport.rs`, `app/first_jobs_walk.rs`): Insert > Character goes at the camera's focus when that's open ground, else on the nearest open ground within 24 units (`open_ground_near`: a Terrain or a wide ground part under its whole footprint, about level), not on top of the block the view is on. If its feet or head would then be off screen, the camera slides without turning to show it (`Viewport::keep_in_view`). The landscape job of the first-jobs walk now goes on to Use this landscape. `docs/editor/tree.md`.
