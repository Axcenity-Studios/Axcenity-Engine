---
date: 2026-12-29
history: Floor plans: breakable railings stop people until they break
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Breakable railings hold until they break**: a breakable floor plan's railings had no unseen guard, so a character walked straight through an unbroken one. They now keep their `RailGuard`s, and a guard is left out when the handrail over it breaks (`breakable::fallen_guards`: a broken `Handrail` piece passing within `GUARD_UNDER` 0.15 of the guard's top middle), so only that stretch opens; a broken baluster leaves it. Tests: `gameplay` `a_breakable_railing_stops_a_character_until_its_handrail_breaks`, `a_shot_that_breaks_a_porch_handrail_opens_the_railing_there_only`, `a_blast_that_breaks_a_porch_railing_lets_people_through_what_broke`; `a_breakable_plans_railing_keeps_its_guard_until_its_handrail_breaks`, `only_the_guards_under_a_broken_handrail_piece_go`. `docs/editor/floor-plans.md`.
