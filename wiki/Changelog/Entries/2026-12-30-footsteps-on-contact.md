---
date: 2026-12-30
---
- **Footsteps are heard as the foot meets the ground** (`sim` `footsteps.rs`, `SETTLED`): a foot lands once it comes down slower than a tenth of the body's height a second, instead of once it stops coming down at all. On the ground it still sinks a little as the body rides over it, so the default walk's steps were heard up to 0.3 s late and unevenly (0.75 s, then 0.52 s apart, where its feet land every 0.63 s). `sim` `the_default_character_steps_evenly_as_it_walks_and_runs` (failing on main since 2026-12-25) passes again; `the_default_characters_steps_land_with_its_feet` now finds a landing where the foot stops coming down quickly. `docs/scripting/api-sound.md`.
