---
date: 2026-12-23
by: Claude
---
- **A movie's cut warms up even when its warm-up is short** (editor `movie.rs` `cut_warm_up`): a cut got a quarter of the movie's warm-up frames, rounded down, so a warm-up under 4 frames gave it none, and the first frame after the cut had no TAA history (14 levels off the settled shot on the PC, which is why `a_dissolves_frames_are_between_its_two_shots` still failed after #1252). A cut now gets at least the start's own warm-up, up to 2 frames.
