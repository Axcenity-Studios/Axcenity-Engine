---
date: 2026-12-29
history: none
pages: none
by: Claude
---
- **Road ends join as one road** (`app/roads.rs` `carried_on`, `carry_on`, `stop_laying`, `LayingRun`; `app/road_ghost.rs` `ghost_carries_on`): a drawing begun at or finished on the end of a road of the same kind carries that road on instead of making a two-arm junction; the road being laid is forgotten once its drawing is put away, so a later drawing can't replace it. Grass keeps off a generated model's own collision pieces rather than its box (`scene/src/grass/pieces.rs`), and `junctions::Paved::near` searches its plan in blocks (`procedural/src/plan_index.rs`). `docs/architecture/splines.md`, Snap to; `docs/rendering/grass.md`.
