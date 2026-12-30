---
date: 2026-12-29
history: none
pages: none
by: Claude
---
- **A let go road point's ground put back in the background** (editor `app/road_ground.rs` `GroundJob`, `ground_frame`, `finish_ground`; `terrain_paths::apply_path_in`): the old ground goes back and the roads near it lay theirs again in a copy of the world on a thread of its own, after the move's undo step is recorded; a click, a key or the next drag goes on meanwhile: a drag let go before the ground is in joins it (`LaidGround::and`, one job from the ground before both), an undo or redo stops it and puts back what its world still owes (`Owed`, by step number); Play, saving, closing with Save and AutoRecover wait for it, opening another project drops it; only roads whose curve comes near the old ground have their lines worked out, and kept ground far from a line is passed over by its blocks' boxes (`ground_back::lays_ground_at_in`, `plan_index::LineBlocks`). Measured (Container, optimized editor, a town of eight roads): the let go 2.6 s and more to 1 ms; the ground in about 7 s later. Then (debug editor, a town of six, 2026-12-30): let go 2.4 ms, a second point grabbed 0.5 s later 59 ms, its let go 3 ms, the moved road's own ground in 0.49 s (1.38 s before the boxes), all of it in 1.4 s, roads made 2.9 s, longest frame 20 ms. `docs/architecture/splines.md`, Laid in the background.
