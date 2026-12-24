---
date: 2026-12-24
history: Running footsteps no longer gallop; posed feet that lift step only as they land
pages: Engine-Systems/Audio
by: Claude
---
- **Even footsteps at a walk and a run** (`sim` `footsteps.rs`): steps made up by stride for "feet that don't move" also fired between real landings whenever a character went further than two strides (0.8 of its height, 4 units) between two of them. The default character's walk (3.5 units a step at 16) and run (7.8 at 32) always did, so a made-up step fell 0.1 to 0.13 s after each landing: a gallop. Made-up steps now wait until neither posed foot has lifted for a second (`FEET_STILL`). Test: `the_default_character_steps_evenly_as_it_walks_and_runs` runs the real default character and its own animations.
