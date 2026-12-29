---
date: 2026-12-29
history: none
pages: none
by: Claude
---
- **Roads laid in the background** (`procedural/src/road_jobs.rs`, `Generators::lay_in_background` / `finish_roads` / `roads_being_made`; editor `app/road_laying.rs`): a road whose inputs changed is made on its own thread from a copy of the world, its old pieces and an outline shown till then; a later edit or an undo drops the job, a failed one keeps the old pieces and says why, and Play and saving wait. Measured (Container, optimized editor, a leg across a town of six roads): the click 5.3 s to 0.12-0.43 s, the roads made 2.1-3.5 s later. `docs/architecture/splines.md`, Laid in the background.
