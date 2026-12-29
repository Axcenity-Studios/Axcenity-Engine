---
date: 2026-12-29
history: none
pages: none
by: Claude
---
- **A let go road point's ground put back in the background** (editor `app/road_ground.rs` `GroundJob`, `ground_frame`, `finish_ground`; `terrain_paths::apply_path_in`): the old ground goes back and the roads near it lay theirs again in a copy of the world on a thread of its own, after the move's undo step is recorded; the next click or key, undo, Play and saving wait for it; only roads whose curve comes near the old ground have their lines worked out. Measured (Container, optimized editor, a town of eight roads): the let go 2.6 s and more to 1 ms; the ground in about 7 s later. `docs/architecture/splines.md`, Laid in the background.
